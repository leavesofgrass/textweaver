//! `settings.toml` and `keymap.toml`.
//!
//! The settings surface mirrors star's reading-relevant keys
//! (the star parity reference, "Settings surface") grouped into TOML tables. Every
//! table keeps unknown keys in `extra`, so a newer or older textweaver never
//! loses a user's settings.
//!
//! Loading is lenient: one invalid value falls back to its default and is
//! reported, instead of resetting the whole file. Saving is atomic, happens
//! only when the app asks, and stores only values that differ from the
//! defaults.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use textweaver_core::{
    CapsIndication, HighlightGranularity, Pitch, PunctuationLevel, Rate, Verbosity, Volume,
};

use crate::sync::ConflictPolicy;
use crate::{Paths, StoreError, atomic_write};

/// The longest structural pause (`[speech] pause_heading_ms` and the
/// others), in milliseconds.
pub const MAX_PAUSE_MS: u32 = 3000;

/// Speech settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SpeechSettings {
    /// Backend id, or `"auto"`.
    pub backend: String,
    /// Speaking rate (star default 265 wpm).
    pub rate: Rate,
    /// Volume.
    pub volume: Volume,
    /// Pitch (star had none).
    pub pitch: Pitch,
    /// Voice id; `None` resolves automatically.
    pub voice: Option<String>,
    /// Substring used to pick a default voice when `voice` is unset.
    /// Defaults to `"eloquence"` (ETI-Eloquence), star's default
    /// `tts_prefer_voice`; `None` means no preference and is stored as
    /// `prefer_voice = ""` so it survives a reload.
    #[serde(with = "empty_is_none")]
    pub prefer_voice: Option<String>,
    /// Starred voices.
    pub favorite_voices: Vec<String>,
    /// Punctuation verbosity.
    pub punctuation: PunctuationLevel,
    /// Speak capitals within words separately.
    pub split_caps: bool,
    /// How capitals are indicated for characters and typing echo.
    pub caps: CapsIndication,
    /// Start reading when a document opens.
    pub auto_play: bool,
    /// Do not speak code blocks.
    pub skip_code: bool,
    /// Named rate presets.
    pub speed_presets: BTreeMap<String, u16>,
    /// The voice to use for each interface language, by language tag
    /// (`es = "eci:es"`): when `[interface] language` changes to a
    /// language listed here, its voice is used. A language not listed
    /// takes the engine's first voice for it, and with none the current
    /// voice stays (Wave 4, W4d).
    pub voices_by_language: BTreeMap<String, String>,
    /// Latency offset for audio-clock word events, in ms (star 120).
    pub latency_offset_ms: u32,
    /// Silence after a heading, in ms at the default rate (shorter at
    /// faster rates); 0 turns it off. At most 3000.
    pub pause_heading_ms: u32,
    /// Silence after a paragraph, in ms at the default rate; 0 turns it
    /// off.
    pub pause_paragraph_ms: u32,
    /// Silence after a list item, in ms at the default rate; 0 turns it
    /// off.
    pub pause_list_item_ms: u32,
    /// Read SSML-style pause markup in a document's text
    /// (`<break time="500ms"/>`) as a pause instead of as text. Off for
    /// documents that quote SSML.
    pub markup_pauses: bool,
    /// The audio output device by its stable id (`tw backends --devices`
    /// lists them); `None` uses the system's default. A device that is
    /// not connected falls back to the default (Wave 7, W7h).
    pub output_device: Option<String>,
    /// Announcement verbosity.
    pub verbosity: Verbosity,
    /// `[speech.eci]`: ETI-Eloquence through the ECI host (ADR-0007).
    pub eci: EciSettings,
    /// `[speech.sapi]`: Windows SAPI5 voices (ADR-0009).
    pub sapi: SapiSettings,
    /// `[speech.apple]`: Apple speech on macOS (ADR-0008).
    pub apple: AppleSettings,
    /// `[speech.dectalk]`: the DECtalk engine (ADR-0021).
    pub dectalk: DectalkSettings,
    /// `[speech.espeak]`: eSpeak NG, in process or in its helper program.
    pub espeak: EspeakSettings,
    /// `[speech.piper]`: Piper neural voices (ADR-0023).
    pub piper: PiperSettings,
    /// `[speech.cw]`: CW (Morse code), the engine that sends the text as
    /// a tone.
    pub cw: CwSettings,
    /// `[speech.voice_params]`: the rate and pitch each voice was last used
    /// at, keyed `"engine:voice"` (`"sapi:David"`); choosing the voice again
    /// brings them back. Written by the voice list, not by hand.
    pub voice_params: BTreeMap<String, RememberedVoice>,
    /// Unknown keys, preserved.
    #[serde(flatten)]
    pub extra: toml::Table,
}

/// Which pronunciation dictionaries the ECI backend loads (ADR-0007): the
/// community IBMTTS dictionaries shipped with textweaver, none, or the
/// user's own directory. Stored as `dictionaries = true`, `false`, or a
/// path string (`"on"` and `"off"` are read too).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum EciDictionaries {
    /// The bundled community dictionaries (the default).
    #[default]
    On,
    /// No dictionaries.
    Off,
    /// Dictionaries from this directory (same layout as the bundled ones).
    Path(PathBuf),
}

impl Serialize for EciDictionaries {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            EciDictionaries::On => s.serialize_bool(true),
            EciDictionaries::Off => s.serialize_bool(false),
            EciDictionaries::Path(p) => s.serialize_str(&p.to_string_lossy()),
        }
    }
}

impl<'de> Deserialize<'de> for EciDictionaries {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Raw {
            Bool(bool),
            Text(String),
        }
        Ok(match Raw::deserialize(d)? {
            Raw::Bool(true) => EciDictionaries::On,
            Raw::Bool(false) => EciDictionaries::Off,
            Raw::Text(t) => match t.trim().to_ascii_lowercase().as_str() {
                "on" | "true" | "yes" | "" => EciDictionaries::On,
                "off" | "false" | "no" | "none" => EciDictionaries::Off,
                _ => EciDictionaries::Path(PathBuf::from(t.trim())),
            },
        })
    }
}

/// `[speech.eci]`: the Eloquence (ECI) backend. The app maps these onto the
/// ECI backend's options at integration; the environment variables
/// (`TEXTWEAVER_ECI_LIBRARY`, `TEXTWEAVER_ECI_DICTIONARIES`,
/// `TEXTWEAVER_ECI_CODE_FACTORY`) still win for one run.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EciSettings {
    /// Pronunciation dictionaries: on (bundled), off, or a directory.
    pub dictionaries: EciDictionaries,
    /// The ECI library to load; unset searches the usual places (an
    /// OpenEVV installation, Voxin on Linux, and Code Factory when
    /// `code_factory` is on).
    pub library: Option<PathBuf>,
    /// Also search Code Factory's "Eloquence for Windows" location. Off by
    /// default: an installed copy is not necessarily licensed for use by
    /// other programs, so textweaver loads it only when the user says so
    /// (ADR-0007).
    pub code_factory: bool,
    /// Unknown keys, preserved.
    #[serde(flatten)]
    pub extra: toml::Table,
}

/// `[speech.sapi]`: Windows SAPI5 voices.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SapiSettings {
    /// Also list the OneCore voices (Microsoft Mark, David, Zira) through
    /// SAPI5. On by default.
    pub onecore: bool,
    /// Unknown keys, preserved.
    #[serde(flatten)]
    pub extra: toml::Table,
}

impl Default for SapiSettings {
    fn default() -> Self {
        SapiSettings {
            onecore: true,
            extra: toml::Table::new(),
        }
    }
}

/// Which Apple speech backend to prefer on macOS.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AppleBackend {
    /// Let textweaver choose (ADR-0008 picks after measuring on a Mac).
    #[default]
    Auto,
    /// `NSSpeechSynthesizer`: the most responsive; the system plays audio.
    NsSpeech,
    /// `AVSpeechSynthesizer`: textweaver plays audio, so word timing
    /// follows the audio clock.
    AvSpeech,
}

impl AppleBackend {
    /// The backend id the speech registry uses, or `None` for automatic.
    pub fn backend_id(self) -> Option<&'static str> {
        match self {
            AppleBackend::Auto => None,
            AppleBackend::NsSpeech => Some("nsspeech"),
            AppleBackend::AvSpeech => Some("avspeech"),
        }
    }
}

/// `[speech.apple]`: Apple speech on macOS.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppleSettings {
    /// Backend preference.
    pub backend: AppleBackend,
    /// Unknown keys, preserved.
    #[serde(flatten)]
    pub extra: toml::Table,
}

/// `[speech.dectalk]`: the DECtalk engine.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DectalkSettings {
    /// The DECtalk library to load; unset searches the usual places
    /// (`TEXTWEAVER_DECTALK_LIBRARY` still wins for one run).
    pub library: Option<PathBuf>,
    /// Unknown keys, preserved.
    #[serde(flatten)]
    pub extra: toml::Table,
}

/// Where eSpeak NG runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EspeakHelper {
    /// The helper program on Windows when it and the library are found,
    /// else in process; in process elsewhere, else the helper.
    #[default]
    Auto,
    /// Always the helper program.
    Always,
    /// Never: always in process.
    Never,
}

/// `[speech.espeak]`: eSpeak NG.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EspeakSettings {
    /// Whether eSpeak NG runs in its helper process (textweaver started
    /// in host mode, `--engine-host espeak`) or inside textweaver.
    pub helper: EspeakHelper,
    /// Unknown keys, preserved.
    #[serde(flatten)]
    pub extra: toml::Table,
}

/// How Piper turns text into phonemes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PiperPhonemizer {
    /// The espeak-ng library when it is installed, else the pure-Rust one.
    #[default]
    Auto,
    /// The espeak-ng library.
    Library,
    /// The pure-Rust phonemizer.
    Rust,
}

/// `[speech.piper]`: Piper neural voices.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PiperSettings {
    /// The folder of Piper voices; unset uses `<data>/piper/voices`
    /// (`TEXTWEAVER_PIPER_VOICES` still wins for one run).
    pub voices: Option<PathBuf>,
    /// The voice to start with, by id; unset takes the first installed.
    pub voice: Option<String>,
    /// How text becomes phonemes.
    pub phonemizer: PiperPhonemizer,
    /// Unknown keys, preserved.
    #[serde(flatten)]
    pub extra: toml::Table,
}

/// The slowest CW speed, in words per minute.
pub const CW_MIN_WPM: u16 = 5;

/// The fastest CW speed, in words per minute.
pub const CW_MAX_WPM: u16 = 50;

/// The lowest and highest CW tone, in hertz.
pub const CW_TONE_RANGE_HZ: (u16, u16) = (200, 1500);

/// The lowest and highest score, in percent, that adds the next Koch
/// character (`[speech.cw] practice_threshold`).
pub const CW_PRACTICE_THRESHOLD: (u8, u8) = (50, 100);

/// The fewest and most characters in a practice group. One drills single
/// characters (beta 7).
pub const CW_PRACTICE_GROUP: (u8, u8) = (1, 10);

/// The shortest and longest pause, in milliseconds, between a group sounded
/// in listening practice and its spoken answer (`[speech.cw]
/// practice_listen_pause_ms`).
pub const CW_PRACTICE_LISTEN_PAUSE_MS: (u16, u16) = (200, 5000);

/// The longest practice time, in minutes, before the session reminder
/// (`[speech.cw] practice_session_minutes`); 0 turns it off.
pub const CW_PRACTICE_SESSION_MINUTES: u8 = 60;

/// The fewest and most groups in a practice round.
pub const CW_PRACTICE_GROUPS: (u8, u8) = (1, 50);

/// The longest wait before a practice group is sent, in milliseconds.
pub const CW_PRACTICE_DELAY_MS: u16 = 5000;

/// The shortest and longest rest of the key that ends a sending turn, in
/// milliseconds (`[speech.cw] practice_send_pause_ms`).
pub const CW_PRACTICE_SEND_PAUSE_MS: (u16, u16) = (1000, 10_000);

/// The fastest keying speed, in words per minute (`[speech.cw]
/// keying_wpm`): a unit of 20 ms, the shortest the decoder believes. The
/// slowest is [`CW_MIN_WPM`]. Equal to `textweaver_cw::MAX_KEYING_WPM`.
pub const CW_MAX_KEYING_WPM: u16 = 60;

/// The lowest and highest keyer weighting, in percent (`[speech.cw]
/// keyer_weight`); 50 is standard.
pub const CW_WEIGHT_RANGE: (u8, u8) = (25, 75);

/// The shortest and longest silence that types a space when keying, in
/// units (`[speech.cw] word_gap`); 5 is standard.
pub const CW_WORD_GAP_RANGE: (u8, u8) = (4, 20);

/// The most elements in one of textweaver's own editing codes
/// (`[speech.cw] code_*`).
pub const CW_CODE_MAX_ELEMENTS: usize = 9;

/// The most pairs in each of the two Shift pair lists (`[speech.cw]
/// code_shift_figures` and `code_shift_signs`).
pub const CW_SHIFT_PAIRS_MAX: usize = 24;

/// The default Morse code of the Shift code: dit dah dah dah dit (WN).
pub const CW_CODE_SHIFT: &str = "dit dah dah dah dit";
/// The default Morse code of the Backspace code: dah dit dit dah dah (XT).
pub const CW_CODE_BACKSPACE: &str = "dah dit dit dah dah";
/// The default Morse code of the Enter code: dit dah dah dit dit dah (PA).
pub const CW_CODE_ENTER: &str = "dit dah dah dit dit dah";
/// The default Morse code of the Space code: dah dah dit dit dah (GA).
pub const CW_CODE_SPACE: &str = "dah dah dit dit dah";
/// The default Morse code of the Escape code: dah dah dit dah dit dit (QI).
pub const CW_CODE_ESCAPE: &str = "dah dah dit dah dit dit";
/// The default Morse code of the command palette code: dah dit dit dah dah
/// dah (DO), the Backspace code and one more dah.
pub const CW_CODE_PALETTE: &str = "dah dit dit dah dah dah";
/// The default Shift pairs for figures: the character keyed, then the
/// sign typed, as a US keyboard types them with Shift.
pub const CW_SHIFT_FIGURES: &str = "3# 5% 6^ 7& 8*";
/// The default Shift pairs for signs: the character keyed, then the sign
/// typed, the nearest relative Morse lacks.
pub const CW_SHIFT_SIGNS: &str = r",< .> /\ '` ([ )] -~ !|";

/// `[speech.cw]`: CW (Morse code). The speeds and the tone apply to the
/// next sentence sent; the rate keys change the character speed while CW
/// is the engine, and the effective speed with it in proportion.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CwSettings {
    /// Character speed in words per minute (PARIS), 5 to 50.
    pub wpm: u16,
    /// Effective (Farnsworth) speed in words per minute: the gaps between
    /// characters and words stretch so the text goes at this speed. At or
    /// above `wpm`, plain spacing.
    pub effective_wpm: u16,
    /// The pitch of sent Morse in hertz, 200 to 1500.
    pub tone_hz: u16,
    /// The tone's level, 0 to 100 percent of full scale (the speech
    /// volume applies on top).
    pub volume: u8,
    /// Send document structure as prosigns (BT around headings and between
    /// paragraphs, AR at the end), and read prosigns written in angle
    /// brackets (`<BT>`).
    pub prosigns: bool,
    /// Show the characters being sent on the status line, so a screen
    /// reader shows them on a Braille display.
    pub status_line: bool,
    /// Keying: how a paddle's contacts become dits and dahs.
    pub keyer: CwKeyer,
    /// Keying: the keyer's speed in words per minute, 5 to 60, or `same`
    /// for the character speed, `wpm`. See [`CwSettings::keying_speed`];
    /// was two settings with `keying_follows` ([`migrate_keying_follows`]).
    pub keying_wpm: CwOrSame<u16>,
    /// Keying: the keyer's speed follows the speed the decoder measured
    /// from a straight key, for a station with a straight key and a
    /// paddle.
    pub keying_speed_from_hand: bool,
    /// Keying: which paddle the keyer remembers: a dit paddle tapped while
    /// a dah sounds is sent next, and the other way around. Was a switch
    /// before beta 7 ([`migrate_keyer_memory`]).
    pub keyer_memory: CwMemory,
    /// Keying: how long a keyer's dah is, in dits, 2.5 to 4.0 in steps of
    /// 0.1; 3 is standard ([`CW_DAH_RANGE`]).
    pub keyer_dah: f64,
    /// Keying: an extra wait before a held paddle repeats, once per hold,
    /// in milliseconds, 0 to 300 in steps of 10; 0 is standard keying.
    pub repeat_pause_ms: u16,
    /// Keying: how much of a dit and its silence is tone, in percent, 25
    /// to 75; 50 is standard.
    pub keyer_weight: u8,
    /// Keying: a contact's chatter is ignored for this many milliseconds
    /// after it changes, 0 to 30; 0 is off.
    pub contact_filter_ms: u8,
    /// Keying: the silence that ends a letter, in units of the decoder's
    /// speed, 1.5 to 6.0 in steps of 0.5; 2 is what the decoder always
    /// used ([`CW_LETTER_GAP_RANGE`]).
    pub letter_gap: f64,
    /// Keying: how the decoder follows the hand.
    pub decoder_patience: CwPatience,
    /// Keying: a silence of `word_gap` units types a space.
    pub auto_space: bool,
    /// Keying: the silence, in units of the decoder's speed, that types a
    /// space, 4 to 20; 5 is standard.
    pub word_gap: u8,
    /// Keying: dit and dah swapped, for every key adapter.
    pub swap_paddles: bool,
    /// Keying: the tone sounds while the key is down.
    pub sidetone: bool,
    /// Keying: the sidetone's pitch in hertz, 200 to 1500, apart from the
    /// pitch of sent Morse (`tone_hz`); both are 600 by default.
    pub sidetone_hz: u16,
    /// Keying: the sidetone asks the sound device for a smaller buffer
    /// of its own, so the tone follows the key sooner. Read when keying
    /// turns on.
    pub sidetone_low_delay: bool,
    /// Keying: the sidetone's level, 0 to 100 percent, or `same` for the
    /// CW level, `volume` (the app's `cw_keying::sidetone_level`).
    pub sidetone_level: CwOrSame<u8>,
    /// Keying: how fast each sidetone rises and falls, in milliseconds, 2
    /// to 15; 5 is what it always used. Never more than half a dit at the
    /// keying speed. Reading in Morse code keeps its own.
    pub sidetone_edge_ms: u8,
    /// Keying: the keyer settings of [`CwKeyProfile`] are remembered for
    /// each key ([`CwSettings::profiles`]).
    pub profile_per_input: bool,
    /// Keying: the keyer settings saved for each key, by the key's name
    /// (`keys`, `mouse`, or a MIDI input's identity made plain). Written by
    /// textweaver, not by hand; never synced.
    pub profiles: BTreeMap<String, CwKeyProfile>,
    /// Keying: the keyboard keys that act as a Morse key.
    pub keys_preset: CwKeys,
    /// Keying: the dit key when `keys_preset` is `custom`, by its W3C UI
    /// Events `code` name (`BracketLeft`), or `none`. Kept as typed.
    pub keys_dit: String,
    /// Keying: the dah key when `keys_preset` is `custom`.
    pub keys_dah: String,
    /// Keying: the straight key when `keys_preset` is `custom`.
    pub keys_straight: String,
    /// Keying: what a press of the dit key does (beta 8, tap keying):
    /// held as a contact, or one dit per press for a key that sends press
    /// and release together. The key's own, never in a key's profile.
    pub keys_dit_action: CwKeyAction,
    /// Keying: what a press of the dah key does.
    pub keys_dah_action: CwKeyAction,
    /// Keying: the pause after the last tapped element that ends a letter,
    /// in milliseconds, 150 to 1500 in steps of 50.
    pub tap_letter_pause_ms: u16,
    /// Keying: the mouse buttons act as a Morse key while keying is on.
    pub mouse_keying: bool,
    /// Keying: the MIDI note of the dit contact, 0 to 127.
    pub dit_note: u8,
    /// Keying: the MIDI note of the dah contact, 0 to 127.
    pub dah_note: u8,
    /// Keying: the MIDI note of a straight key, 0 to 127.
    pub straight_note: u8,
    /// Keying: the MIDI channel listened to, 1 to 16, or 0 for any.
    pub midi_channel: u8,
    /// Keying: the chosen MIDI input's identity; empty for automatic, and
    /// [`CW_MIDI_OFF`] for no MIDI input at all.
    pub midi_input: String,
    /// Keying: the chosen MIDI input's name, kept to find it again when
    /// its identity changes. Written with `midi_input`, not by hand.
    pub midi_input_name: String,
    /// Keying: where keyed text is typed.
    pub typing_in: CwTypingIn,
    /// Keying: textweaver's own codes for editing (the `code_*` settings)
    /// are Morse characters.
    pub extended_codes: bool,
    /// Keying: the Shift code, as dits and dahs in words; empty is off.
    pub code_shift: String,
    /// Keying: the Backspace code; empty is off.
    pub code_backspace: String,
    /// Keying: the Enter code; empty is off.
    pub code_enter: String,
    /// Keying: the Space code; empty is off.
    pub code_space: String,
    /// Keying: the Escape code; empty is off.
    pub code_escape: String,
    /// Keying: the command palette code; empty is off.
    pub code_palette: String,
    /// Keying: what Shift types before a figure, as pairs of two
    /// characters (the one keyed, the sign typed) with a space between.
    pub code_shift_figures: String,
    /// Keying: what Shift types before a sign, pairs as in
    /// `code_shift_figures`.
    pub code_shift_signs: String,
    /// The one switch for every Morse code feature (beta 8): CW as a
    /// speech engine, keying, the key setup, practice and the code tree
    /// are shown in both apps only while it is on. Off by default; the
    /// `tw cw` commands run either way. Nothing here is erased when it is
    /// off.
    pub features: bool,
    /// The user set `features`, or textweaver turned it on once for a
    /// reader whose settings or records showed Morse use
    /// (`textweaver_app`). While this is false, that rule is tried at each
    /// start; once true, the stored value of `features` stands. Written
    /// with `features`, not by hand.
    pub features_explicit: bool,
    /// Learning: the Morse code learning tools (the practice drills,
    /// practice progress and the code tree) are in the menus and the
    /// command palette. Off by default; keying does not need it.
    pub learning: bool,
    /// Learning: the user set `learning` (by its command, a settings
    /// screen or JSON-RPC). While this is false, a practice record turns
    /// the tools on when settings load (`textweaver_app`), so a learner
    /// who practiced before keeps them; once true, the stored value of
    /// `learning` stands, off included. Written with `learning`, not by
    /// hand.
    pub learning_explicit: bool,
    /// Practice: the score, in percent of a round, that adds the next
    /// Koch character (50 to 100; 90 is the Koch method's usual mark).
    pub practice_threshold: u8,
    /// Practice: the characters in each group (1 to 10).
    pub practice_group: u8,
    /// Practice: the groups in a round, after which the score is said and
    /// kept (1 to 50).
    pub practice_groups: u8,
    /// Practice: the quiet before a group is sent, in milliseconds (0 to
    /// 5000), after the time spoken messages are expected to take.
    pub practice_delay_ms: u16,
    /// Practice: copy what is sent, send what is shown, listen, or echo.
    /// The practice record keeps its own two ways ([`CwPracticeMode`]).
    pub practice_mode: CwPracticeModeChoice,
    /// Practice: characters missed lately come up more often.
    pub practice_weighting: bool,
    /// Practice: the rest of the key, in milliseconds (1000 to 10000),
    /// that ends a sending turn.
    pub practice_send_pause_ms: u16,
    /// Practice: in listening practice, the pause in milliseconds (200 to
    /// 5000) between a group sounded and its spoken answer.
    pub practice_listen_pause_ms: u16,
    /// Practice: the order in which the Koch course adds characters.
    pub practice_order: CwPracticeOrder,
    /// Practice: the learner's own order, the characters in the order to
    /// learn them, used when `practice_order` is `custom`. Kept as typed.
    pub practice_order_custom: String,
    /// Practice: the minutes of practice (0 to 60) after which a reminder
    /// says it is a good place to stop; 0 is off.
    pub practice_session_minutes: u8,
    /// The code tree: a move sounds the code of the new place.
    pub tree_sound: bool,
    /// The code tree's drawing in the app: the whole tree in view, or
    /// following the place at `tree_zoom`.
    pub tree_view: CwTreeViewMode,
    /// The code tree's drawing in the app: its zoom when it follows the
    /// place, in percent of the 32 pixel cell, 75 to 300 in steps of 25.
    pub tree_zoom: u16,
    /// The code tree's drawing in the app: left to right, top down, or
    /// whichever gives the larger cells.
    pub tree_direction: CwTreeDirection,
    /// The code tree: only the characters of the Koch lesson are shown.
    pub tree_lesson_only: bool,
    /// Unknown keys, preserved.
    #[serde(flatten)]
    pub extra: toml::Table,
}

/// `[speech.cw] midi_input` for no MIDI input: keying listens to none.
pub const CW_MIDI_OFF: &str = "off";

/// True when `text` is [`CW_MIDI_OFF`] in any letter case, spaces around
/// it ignored: no MIDI input at all, never an input's name.
fn is_midi_off(text: &str) -> bool {
    text.trim().eq_ignore_ascii_case(CW_MIDI_OFF)
}

impl CwSettings {
    /// True when `text`, as typed or read for `midi_input`, means no MIDI
    /// input: [`CW_MIDI_OFF`] in any letter case, spaces around it
    /// ignored. It is never an input's name.
    pub fn is_midi_off(text: &str) -> bool {
        is_midi_off(text)
    }

    /// The speed the keyer starts at, in words per minute: `keying_wpm`,
    /// or the character speed `wpm` when it is `same`. With the speed taken
    /// from the straight key, the app follows the hand from there (D10).
    pub fn keying_speed(&self) -> u16 {
        self.keying_wpm.or(self.wpm)
    }

    /// The sidetone's level in percent: `sidetone_level`, or the CW level
    /// `volume` when it is `same`.
    pub fn sidetone_level(&self) -> u8 {
        self.sidetone_level.or(self.volume)
    }

    /// True when keying listens to no MIDI input (`midi_input` is
    /// [`CW_MIDI_OFF`]).
    pub fn midi_off(&self) -> bool {
        is_midi_off(&self.midi_input)
    }

    /// The keyer settings a key's profile keeps, as they are now.
    pub fn key_profile(&self) -> CwKeyProfile {
        CwKeyProfile {
            keyer: self.keyer,
            keying_wpm: self.keying_wpm,
            swap_paddles: self.swap_paddles,
            keyer_memory: self.keyer_memory,
            keyer_weight: self.keyer_weight,
            keyer_dah: self.keyer_dah,
            contact_filter_ms: self.contact_filter_ms,
            repeat_pause_ms: self.repeat_pause_ms,
        }
    }

    /// A key's saved profile made the settings in effect.
    pub fn use_profile(&mut self, p: CwKeyProfile) {
        self.keyer = p.keyer;
        self.keying_wpm = p.keying_wpm;
        self.swap_paddles = p.swap_paddles;
        self.keyer_memory = p.keyer_memory;
        self.keyer_weight = p.keyer_weight;
        self.keyer_dah = p.keyer_dah;
        self.contact_filter_ms = p.contact_filter_ms;
        self.repeat_pause_ms = p.repeat_pause_ms;
    }
}

/// The keying speed's change of one step: one word per minute.
pub const CW_KEYING_STEP: u16 = 1;

/// The keying speed a new user starts at, in words per minute
/// (`[speech.cw] keying_wpm`'s default since beta 7).
pub const CW_KEYING_START_WPM: u16 = 12;

/// A keyer's dah length, in dits (`[speech.cw] keyer_dah`): the shortest,
/// the longest and the default. Steps of 0.1.
pub const CW_DAH_RANGE: (f64, f64, f64) = (2.5, 4.0, 3.0);

/// The longest repeat pause, in milliseconds (`[speech.cw]
/// repeat_pause_ms`), and its step.
pub const CW_REPEAT_PAUSE_MS: (u16, u16) = (300, 10);

/// The longest contact filter, in milliseconds (`[speech.cw]
/// contact_filter_ms`).
pub const CW_CONTACT_FILTER_MS: u8 = 30;

/// The letter gap, in units (`[speech.cw] letter_gap`): the shortest, the
/// longest and the default. Steps of 0.5.
pub const CW_LETTER_GAP_RANGE: (f64, f64, f64) = (1.5, 6.0, 2.0);

/// The sidetone's edge, in milliseconds (`[speech.cw] sidetone_edge_ms`):
/// the shortest, the longest and the default.
pub const CW_SIDETONE_EDGE_MS: (u8, u8, u8) = (2, 15, 5);

/// `value` on the steps of `step` within `range` (smallest, largest,
/// default): the nearest step, kept within the range; the default when
/// it is not a number. A value already on a step is given back exactly.
pub fn cw_stepped(value: f64, range: (f64, f64, f64), step: f64) -> f64 {
    let (lo, hi, default) = range;
    if !value.is_finite() {
        return default;
    }
    let stepped = ((value.clamp(lo, hi) / step).round() * step).clamp(lo, hi);
    // Ten thousandths: 3.1 stays 3.1, not 3.1000000000000005.
    let tidy = (stepped * 10_000.0).round() / 10_000.0;
    if (tidy - value).abs() < 1e-9 {
        value
    } else {
        tidy
    }
}

/// `[speech.cw] decoder_patience`: how the decoder follows the hand.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CwPatience {
    /// An even hand that changes speed: a new speed is followed sooner.
    Steady,
    /// The decoder as it always was. The default.
    #[default]
    Normal,
    /// A hand whose dits and dahs wander: a smaller difference between
    /// them is believed.
    Loose,
}

/// What `[speech.cw.profiles.<key>]` keeps for one key: the keyer
/// settings that belong to the key rather than the person.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CwKeyProfile {
    /// `keyer`.
    pub keyer: CwKeyer,
    /// `keying_wpm`.
    pub keying_wpm: CwOrSame<u16>,
    /// `swap_paddles`.
    pub swap_paddles: bool,
    /// `keyer_memory`.
    pub keyer_memory: CwMemory,
    /// `keyer_weight`.
    pub keyer_weight: u8,
    /// `keyer_dah`.
    pub keyer_dah: f64,
    /// `contact_filter_ms`.
    pub contact_filter_ms: u8,
    /// `repeat_pause_ms`.
    pub repeat_pause_ms: u16,
}

impl Default for CwKeyProfile {
    fn default() -> Self {
        CwSettings::default().key_profile()
    }
}

impl CwKeyProfile {
    /// The `[speech.cw]` settings this profile sets, as `(key, value)` in
    /// JSON, in the order of the settings screen.
    pub fn settings(&self) -> Vec<(&'static str, serde_json::Value)> {
        let keyer = serde_json::to_value(self.keyer).unwrap_or_default();
        vec![
            ("keyer", keyer),
            (
                "keying_wpm",
                serde_json::to_value(self.keying_wpm).unwrap_or_default(),
            ),
            ("swap_paddles", self.swap_paddles.into()),
            (
                "keyer_memory",
                serde_json::to_value(self.keyer_memory).unwrap_or_default(),
            ),
            ("keyer_weight", self.keyer_weight.into()),
            ("keyer_dah", self.keyer_dah.into()),
            ("contact_filter_ms", self.contact_filter_ms.into()),
            ("repeat_pause_ms", self.repeat_pause_ms.into()),
        ]
    }
}

/// A number, or the word `same` for a value taken from another setting:
/// `[speech.cw] keying_wpm` (the character speed) and `sidetone_level`
/// (CW volume). Written as the number or as `"same"`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CwOrSame<T> {
    /// The other setting's value.
    Same,
    /// A value of its own.
    Own(T),
}

impl<T: Copy> CwOrSame<T> {
    /// The value of its own, or `same` when it is the other setting's.
    pub fn or(self, same: T) -> T {
        match self {
            CwOrSame::Same => same,
            CwOrSame::Own(v) => v,
        }
    }
}

impl<T: Serialize> Serialize for CwOrSame<T> {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            CwOrSame::Same => s.serialize_str(CW_SAME),
            CwOrSame::Own(v) => v.serialize(s),
        }
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for CwOrSame<T> {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Raw<T> {
            Own(T),
            Word(String),
        }
        match Raw::<T>::deserialize(d)? {
            Raw::Own(v) => Ok(CwOrSame::Own(v)),
            Raw::Word(w) if w.trim().eq_ignore_ascii_case(CW_SAME) => Ok(CwOrSame::Same),
            Raw::Word(w) => Err(serde::de::Error::custom(format!(
                "expected a number or \"{CW_SAME}\", found \"{w}\""
            ))),
        }
    }
}

/// How [`CwOrSame::Same`] is written in `settings.toml`.
pub const CW_SAME: &str = "same";

/// Turns `[speech.cw] keying_follows` of textweaver before beta 7's wave 4
/// into `keying_wpm`, in a parsed `settings.toml` or an import:
/// `keying_follows = true` makes `keying_wpm = "same"`; false keeps the
/// number, or, with no number saved, writes the old default
/// (`OLD_KEYING_WPM`) so the file keeps its meaning. The old key is
/// removed. Returns whether it was found.
pub fn migrate_keying_follows(table: &mut toml::Table) -> bool {
    let Some(cw) = table
        .get_mut("speech")
        .and_then(toml::Value::as_table_mut)
        .and_then(|s| s.get_mut("cw"))
        .and_then(toml::Value::as_table_mut)
    else {
        return false;
    };
    let Some(old) = cw.remove("keying_follows") else {
        return false;
    };
    if old.as_bool() == Some(true) {
        cw.insert("keying_wpm".into(), toml::Value::String(CW_SAME.into()));
    } else if !cw.contains_key("keying_wpm") {
        cw.insert(
            "keying_wpm".into(),
            toml::Value::Integer(i64::from(OLD_KEYING_WPM)),
        );
    }
    true
}

/// The keying speed's default before beta 7's wave 4, in words per minute.
/// A file that turned `keying_follows` off and kept that default keeps it.
pub const OLD_KEYING_WPM: u16 = 20;

/// `[speech.cw] keyer_memory`: which paddle the keyer remembers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CwMemory {
    /// Dit and dah memory. The default.
    #[default]
    Both,
    /// Dit memory only.
    Dit,
    /// Dah memory only.
    Dah,
    /// No memory.
    Off,
}

impl CwMemory {
    /// True when the keyer remembers a dit.
    pub fn dit(self) -> bool {
        matches!(self, CwMemory::Both | CwMemory::Dit)
    }

    /// True when the keyer remembers a dah.
    pub fn dah(self) -> bool {
        matches!(self, CwMemory::Both | CwMemory::Dah)
    }
}

/// Turns the switch `[speech.cw] keyer_memory` of textweaver before beta 7
/// into its choice, in a parsed `settings.toml` or an import: `false`
/// becomes `off` and `true` becomes `both`, so a file keeps its meaning.
/// Returns whether a switch was found.
pub fn migrate_keyer_memory(table: &mut toml::Table) -> bool {
    let Some(cw) = table
        .get_mut("speech")
        .and_then(toml::Value::as_table_mut)
        .and_then(|s| s.get_mut("cw"))
        .and_then(toml::Value::as_table_mut)
    else {
        return false;
    };
    let Some(on) = cw.get("keyer_memory").and_then(toml::Value::as_bool) else {
        return false;
    };
    let choice = if on { "both" } else { "off" };
    cw.insert("keyer_memory".into(), toml::Value::String(choice.into()));
    true
}

/// A Morse code written as dits and dahs, in words ("dit dah") or as dots
/// and dashes (".-"), in any case, spaces free: the code in words, lower
/// case, one space between; `None` when it is not one to
/// [`CW_CODE_MAX_ELEMENTS`] elements. An empty text is `Some("")`, a code
/// turned off.
pub fn cw_code_in_words(text: &str) -> Option<String> {
    let mut elements: Vec<&str> = Vec::new();
    for token in text.split_whitespace() {
        if token.eq_ignore_ascii_case("dit") {
            elements.push("dit");
        } else if token.eq_ignore_ascii_case("dah") {
            elements.push("dah");
        } else if token.chars().all(|c| c == '.' || c == '-') {
            elements.extend(token.chars().map(|c| if c == '.' { "dit" } else { "dah" }));
        } else {
            return None;
        }
    }
    (elements.len() <= CW_CODE_MAX_ELEMENTS).then(|| elements.join(" "))
}

/// True when `text` is a list of Shift pairs: items of exactly two
/// characters with spaces between, at most [`CW_SHIFT_PAIRS_MAX`].
pub fn cw_shift_pairs_shaped(text: &str) -> bool {
    let items: Vec<&str> = text.split_whitespace().collect();
    items.len() <= CW_SHIFT_PAIRS_MAX && items.iter().all(|i| i.chars().count() == 2)
}

impl Default for CwSettings {
    fn default() -> Self {
        CwSettings {
            wpm: 20,
            effective_wpm: 10,
            tone_hz: 600,
            volume: 50,
            prosigns: true,
            status_line: true,
            keyer: CwKeyer::default(),
            // Beta 7, wave 4 (B3): a new user keys at 12, apart from the
            // character speed.
            keying_wpm: CwOrSame::Own(CW_KEYING_START_WPM),
            keying_speed_from_hand: false,
            keyer_memory: CwMemory::Both,
            keyer_dah: CW_DAH_RANGE.2,
            repeat_pause_ms: 0,
            keyer_weight: 50,
            contact_filter_ms: 0,
            letter_gap: CW_LETTER_GAP_RANGE.2,
            decoder_patience: CwPatience::default(),
            auto_space: true,
            word_gap: 5,
            swap_paddles: false,
            sidetone: true,
            sidetone_hz: 600,
            sidetone_low_delay: true,
            sidetone_level: CwOrSame::Same,
            sidetone_edge_ms: 5,
            profile_per_input: false,
            profiles: BTreeMap::new(),
            keys_preset: CwKeys::default(),
            keys_dit: "BracketLeft".into(),
            keys_dah: "BracketRight".into(),
            keys_straight: "none".into(),
            keys_dit_action: CwKeyAction::Hold,
            keys_dah_action: CwKeyAction::Hold,
            tap_letter_pause_ms: CW_TAP_LETTER_PAUSE_MS.3,
            mouse_keying: false,
            // The N6ARA TinyMIDI's and the CTR2 MIDI's documented notes.
            dit_note: 20,
            dah_note: 21,
            straight_note: 30,
            midi_channel: 0,
            midi_input: String::new(),
            midi_input_name: String::new(),
            typing_in: CwTypingIn::default(),
            extended_codes: true,
            code_shift: CW_CODE_SHIFT.into(),
            code_backspace: CW_CODE_BACKSPACE.into(),
            code_enter: CW_CODE_ENTER.into(),
            code_space: CW_CODE_SPACE.into(),
            code_escape: CW_CODE_ESCAPE.into(),
            code_palette: CW_CODE_PALETTE.into(),
            code_shift_figures: CW_SHIFT_FIGURES.into(),
            code_shift_signs: CW_SHIFT_SIGNS.into(),
            features: false,
            features_explicit: false,
            learning: false,
            learning_explicit: false,
            practice_threshold: 90,
            practice_group: 5,
            practice_groups: 10,
            practice_delay_ms: 1000,
            practice_mode: CwPracticeModeChoice::default(),
            practice_weighting: true,
            practice_send_pause_ms: 3000,
            practice_listen_pause_ms: 1300,
            practice_order: CwPracticeOrder::default(),
            practice_order_custom: String::new(),
            practice_session_minutes: 15,
            tree_sound: true,
            tree_view: CwTreeViewMode::default(),
            tree_zoom: CW_TREE_ZOOM.2,
            tree_direction: CwTreeDirection::default(),
            tree_lesson_only: false,
            extra: toml::Table::new(),
        }
    }
}

/// `[speech.cw] keyer`: how a paddle's contacts become dits and dahs when
/// keying Morse code.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CwKeyer {
    /// Iambic mode B, with dot and dash memory: a squeeze released during
    /// an element adds the opposite element. The default.
    #[default]
    IambicB,
    /// Iambic mode A, with dot and dash memory: a squeeze released during
    /// an element ends after it.
    IambicA,
    /// No keyer: either contact keys the tone, as a straight key.
    Straight,
    /// Ultimatic: with both paddles held, the one pressed last is sent.
    Ultimatic,
    /// Single lever: the paddle pressed first is sent; the other waits
    /// until it is let go.
    SingleLever,
    /// Bug: the dit paddle sends timed dits, the dah paddle keys the tone
    /// by hand.
    Bug,
}

/// `[speech.cw] keys_preset`: the keyboard keys that act as a Morse key
/// while keying is on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CwKeys {
    /// Left Control and the left bracket are the dit, Right Control and
    /// the right bracket the dah. The default.
    #[default]
    ControlAndBrackets,
    /// The two Control keys only.
    Control,
    /// The two bracket keys only.
    Brackets,
    /// The keys named in `keys_dit`, `keys_dah` and `keys_straight`.
    Custom,
    /// No keyboard key is a Morse key.
    Off,
}

/// `[speech.cw] keys_dit_action` and `keys_dah_action`: what a press of
/// a keyboard Morse key does (beta 8, tap keying).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CwKeyAction {
    /// The key is a contact, closed while held. The default.
    #[default]
    Hold,
    /// Each press sends one element, whatever its length: for keys that
    /// send press and release together, as many page turners do.
    Tap,
}

/// The tap letter pause, in milliseconds (`[speech.cw]
/// tap_letter_pause_ms`): the shortest, the longest, the step and the
/// default.
pub const CW_TAP_LETTER_PAUSE_MS: (u16, u16, u16, u16) = (150, 1500, 50, 400);

/// `[speech.cw] typing_in`: where Morse code from a key is typed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CwTypingIn {
    /// The document in edit mode, prompts, the find box, the command
    /// palette, list filters and practice answers. The default.
    #[default]
    Everywhere,
    /// The document in edit mode, and practice answers.
    Document,
}

/// How a practice round was answered, as the practice record keeps it
/// (`cw-practice.json`): copied or sent. The setting has four ways
/// ([`CwPracticeModeChoice`]); the record keeps these two, so the last
/// release still reads it (an echo round is kept as sending, a listening
/// round keeps no score).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CwPracticeMode {
    /// A group is sent; the learner types or keys what they heard. The
    /// default.
    #[default]
    Copy,
    /// A group is shown; the learner keys it.
    Send,
}

/// `[speech.cw] practice_mode`: how a practice round is answered.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CwPracticeModeChoice {
    /// A group is sent; the learner types or keys what they heard. The
    /// default.
    #[default]
    Copy,
    /// A group is shown; the learner keys it.
    Send,
    /// A group is sent, then after a pause its answer is spoken; nothing
    /// is typed or scored.
    Listen,
    /// A group is sent and not shown; the learner keys it back, judged as
    /// sending is.
    Echo,
}

impl CwPracticeModeChoice {
    /// The way the practice record keeps a round in this mode: echo is
    /// kept as sending; listening keeps no score, so `None`.
    pub fn recorded(self) -> Option<CwPracticeMode> {
        match self {
            CwPracticeModeChoice::Copy => Some(CwPracticeMode::Copy),
            CwPracticeModeChoice::Send | CwPracticeModeChoice::Echo => Some(CwPracticeMode::Send),
            CwPracticeModeChoice::Listen => None,
        }
    }
}

/// `[speech.cw] practice_order`: the order in which the Koch course adds
/// characters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CwPracticeOrder {
    /// Learn CW Online's order, K M U R E S and on. The default.
    #[default]
    Lcwo,
    /// CW Academy's beginner order: letters, figures and signs.
    Cwa,
    /// The learner's own order (`practice_order_custom`).
    Custom,
}

/// `[speech.cw] tree_view`: what the code tree's drawing shows in the app.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CwTreeViewMode {
    /// The whole tree: the cells shrink until every node is in view. The
    /// default.
    #[default]
    Whole,
    /// Follow my place: the cells keep their zoom, and the drawing scrolls
    /// with the place.
    Follow,
}

/// `[speech.cw] tree_direction`: which way the code tree's drawing runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CwTreeDirection {
    /// The direction whose whole-tree cell is larger in the room the
    /// drawing has. The default.
    #[default]
    Auto,
    /// Left to right: dit above, dah below.
    Across,
    /// Top down: the start at the top, dit to the left, dah to the right,
    /// as the printed charts draw it.
    Down,
}

/// The code tree's zoom (`[speech.cw] tree_zoom`), in percent of the 32
/// pixel cell: the smallest, the largest and the default.
pub const CW_TREE_ZOOM: (u16, u16, u16) = (75, 300, 100);

/// The step of the code tree's zoom, in percent.
pub const CW_TREE_ZOOM_STEP: u16 = 25;

/// `zoom` as a step of the code tree's zoom: the nearest step within
/// [`CW_TREE_ZOOM`].
pub fn cw_tree_zoom_step(zoom: u16) -> u16 {
    let (lo, hi, _) = CW_TREE_ZOOM;
    let s = CW_TREE_ZOOM_STEP;
    (zoom.saturating_add(s / 2) / s * s).clamp(lo, hi)
}

/// The rate and pitch a voice was last used at (`[speech.voice_params]`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RememberedVoice {
    /// Words per minute.
    pub rate: u16,
    /// Semitones from the voice's own pitch.
    #[serde(default)]
    pub pitch: i8,
}

impl Default for SpeechSettings {
    fn default() -> Self {
        SpeechSettings {
            backend: "auto".into(),
            rate: Rate::default(),
            volume: Volume::default(),
            pitch: Pitch::default(),
            voice: None,
            prefer_voice: Some("eloquence".to_owned()),
            favorite_voices: Vec::new(),
            punctuation: PunctuationLevel::default(),
            split_caps: false,
            caps: CapsIndication::default(),
            auto_play: false,
            skip_code: false,
            speed_presets: [
                ("skim", 350),
                ("normal", 265),
                ("study", 200),
                ("slow", 150),
            ]
            .into_iter()
            .map(|(k, v)| (k.to_owned(), v))
            .collect(),
            voices_by_language: BTreeMap::new(),
            latency_offset_ms: 120,
            pause_heading_ms: 400,
            pause_paragraph_ms: 300,
            pause_list_item_ms: 150,
            markup_pauses: true,
            output_device: None,
            verbosity: Verbosity::default(),
            eci: EciSettings::default(),
            sapi: SapiSettings::default(),
            apple: AppleSettings::default(),
            dectalk: DectalkSettings::default(),
            espeak: EspeakSettings::default(),
            piper: PiperSettings::default(),
            cw: CwSettings::default(),
            voice_params: BTreeMap::new(),
            extra: toml::Table::new(),
        }
    }
}

/// `Option<String>` stored as a string, with `""` for `None`. Used where the
/// default is `Some`, since TOML has no null and an omitted key would bring
/// the default back.
mod empty_is_none {
    use serde::{Deserialize, Deserializer, Serializer};

    pub(super) fn serialize<S: Serializer>(v: &Option<String>, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(v.as_deref().unwrap_or(""))
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
        let s = String::deserialize(d)?;
        Ok((!s.is_empty()).then_some(s))
    }
}

/// Settings that are stored but deliberately not read yet, as
/// `(section.field, reason)`. A test (`tests/it/settings_used.rs`) fails when a
/// setting is read nowhere and is not listed here, and when a listed one is
/// read after all (star's lesson: a stored setting must work).
///
/// Beta 7: the Morse settings land before the code that reads them. Each
/// line names the task that wires it; that builder removes the line, and
/// `cargo xtask release` cannot pass while one is left.
pub const RESERVED_SETTINGS: &[(&str, &str)] = &[];

/// Settings that were removed, as `(section.key, reason)`. Loading drops
/// them from `settings.toml` (they are never kept as unknown keys), and the
/// next save leaves them out.
pub const REMOVED_SETTINGS: &[(&str, &str)] = &[(
    "reading_aids.font.fetch_missing",
    "textweaver downloads a reading font (Lexend) only when you choose it and agree; a missing font is named, and the reading guide says where to get it",
)];

/// Settings whose key was renamed, as dotted paths: the old key, then the
/// new one. A `settings.toml` or an import with the old key keeps its
/// value under the new key, so a rename never loses what a user set
/// (star lost such values: its loader dropped a key missing from its
/// defaults before its migration saw it). [`rename_legacy_settings_with`]
/// is tested with a table of its own.
///
/// - `reading.sync_conflict_policy` became `sync.position_policy` (the sync
///   wave, ADR-0049); its old values `highest_progress` and `manual` read
///   as `furthest` and `ask`.
/// - `editing.author` became `authoring.author` (task B1-t2), when the
///   name came to be written on comments and changes saved to Word files
///   as well as on documents made from a template.
pub const RENAMED_SETTINGS: &[(&str, &str)] = &[
    ("reading.sync_conflict_policy", "sync.position_policy"),
    ("editing.author", "authoring.author"),
];

/// Moves the [`RENAMED_SETTINGS`] in a parsed `settings.toml` to their new
/// keys; returns each rename done. A value already under the new key wins.
pub fn rename_legacy_settings(table: &mut toml::Table) -> Vec<(&'static str, &'static str)> {
    rename_legacy_settings_with(table, RENAMED_SETTINGS)
}

/// [`rename_legacy_settings`] with the renames in `renames`.
pub fn rename_legacy_settings_with(
    table: &mut toml::Table,
    renames: &[(&'static str, &'static str)],
) -> Vec<(&'static str, &'static str)> {
    fn take(table: &mut toml::Table, path: &str) -> Option<toml::Value> {
        let mut parts: Vec<&str> = path.split('.').collect();
        let last = parts.pop()?;
        let mut cur = table;
        for p in parts {
            cur = cur.get_mut(p)?.as_table_mut()?;
        }
        cur.remove(last)
    }
    fn put(table: &mut toml::Table, path: &str, value: toml::Value) -> bool {
        let mut parts: Vec<&str> = path.split('.').collect();
        let Some(last) = parts.pop() else {
            return false;
        };
        let mut cur = table;
        for p in parts {
            let next = cur
                .entry(p.to_owned())
                .or_insert_with(|| toml::Value::Table(toml::Table::new()));
            let Some(t) = next.as_table_mut() else {
                return false;
            };
            cur = t;
        }
        if cur.contains_key(last) {
            return false;
        }
        cur.insert(last.to_owned(), value);
        true
    }
    let mut done = Vec::new();
    for &(old, new) in renames {
        if let Some(v) = take(table, old) {
            put(table, new, v);
            done.push((old, new));
        }
    }
    done
}

/// Drops the [`REMOVED_SETTINGS`] from a parsed `settings.toml`; returns
/// the keys that were there.
pub fn drop_removed_settings(table: &mut toml::Table) -> Vec<&'static str> {
    let mut found = Vec::new();
    for (path, _) in REMOVED_SETTINGS {
        let mut parts: Vec<&str> = path.split('.').collect();
        let Some(last) = parts.pop() else { continue };
        let mut cur = Some(&mut *table);
        for p in parts {
            cur = cur
                .and_then(|t| t.get_mut(p))
                .and_then(toml::Value::as_table_mut);
        }
        if cur.and_then(|t| t.remove(last)).is_some() {
            found.push(*path);
        }
    }
    found
}

/// Reading highlight settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HighlightSettings {
    /// Highlight the spoken text at all.
    pub enabled: bool,
    /// Word, sentence, or both.
    pub granularity: HighlightGranularity,
    /// Visual lead (positive) or lag (negative) in words, -5..=5.
    pub lead_words: i8,
    /// Timer pacing speed multiplier, 0.5..=1.5.
    pub speed: f32,
    /// Word highlight color laid over the theme's spoken-word style: a name
    /// (`cyan`, `yellow`, ...) or `#rrggbb`; `"theme"` (the default) keeps
    /// the theme's own.
    pub color: String,
    /// Sentence highlight color laid over the theme's spoken-sentence
    /// style; `None` (or `"theme"`) keeps the theme's own.
    pub sentence_color: Option<String>,
    /// The named highlight palette (`[[highlight.palette]]`): up to
    /// [`PALETTE_MAX`] entries, each a name the reader writes, a color and
    /// a shape. The first five have keys of their own (Alt+1 to Alt+5
    /// by default).
    pub palette: Vec<PaletteEntry>,
    /// Unknown keys, preserved.
    #[serde(flatten)]
    pub extra: toml::Table,
}

impl Default for HighlightSettings {
    fn default() -> Self {
        HighlightSettings {
            enabled: true,
            granularity: HighlightGranularity::default(),
            lead_words: 1,
            speed: 1.0,
            color: "theme".into(),
            sentence_color: None,
            palette: default_palette(),
            extra: toml::Table::new(),
        }
    }
}

/// The most entries the highlight palette keeps.
pub const PALETTE_MAX: usize = 8;

/// How a palette entry's highlights are drawn besides their color, so no
/// two entries differ by color alone: the terminal gives each shape its
/// own text attributes, the window its own mark, and BRF each entry its
/// own typeform.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HighlightShape {
    /// A single underline.
    #[default]
    Underline,
    /// A double underline.
    DoubleUnderline,
    /// Bold text.
    Bold,
    /// A dotted underline.
    Dotted,
    /// A bracket at each end.
    Brackets,
    /// A symbol before the highlighted text.
    Symbol,
}

impl HighlightShape {
    /// Every shape, in the order the palette's defaults use them.
    pub const ALL: [HighlightShape; 6] = [
        HighlightShape::Underline,
        HighlightShape::DoubleUnderline,
        HighlightShape::Brackets,
        HighlightShape::Dotted,
        HighlightShape::Bold,
        HighlightShape::Symbol,
    ];

    /// The stored name: `double_underline`.
    pub fn as_str(self) -> &'static str {
        match self {
            HighlightShape::Underline => "underline",
            HighlightShape::DoubleUnderline => "double_underline",
            HighlightShape::Bold => "bold",
            HighlightShape::Dotted => "dotted",
            HighlightShape::Brackets => "brackets",
            HighlightShape::Symbol => "symbol",
        }
    }
}

/// One entry of the highlight palette.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PaletteEntry {
    /// The name the reader gave it ("important", "ask the professor"),
    /// said with each of its highlights.
    pub name: String,
    /// A color name (`yellow`, `skyblue`) or `#rrggbb`.
    pub color: String,
    /// How it is drawn besides its color.
    pub shape: HighlightShape,
}

impl Default for PaletteEntry {
    fn default() -> Self {
        PaletteEntry {
            name: String::new(),
            color: "yellow".into(),
            shape: HighlightShape::Underline,
        }
    }
}

/// The starting palette: star's five highlight colors (yellow, green,
/// cyan, pink, orange, in its Ctrl+Shift+1 to 5 order), each with a study
/// name and a shape of its own. A highlight made before the palette (its
/// color only) takes the entry of its color.
pub fn default_palette() -> Vec<PaletteEntry> {
    [
        ("important", "yellow"),
        ("define", "green"),
        ("question", "cyan"),
        ("example", "pink"),
        ("review", "orange"),
    ]
    .into_iter()
    .zip(HighlightShape::ALL)
    .map(|((name, color), shape)| PaletteEntry {
        name: name.into(),
        color: color.into(),
        shape,
    })
    .collect()
}

/// How tables are read aloud.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TableMode {
    /// With row and column context.
    #[default]
    Structured,
    /// Cell text only.
    Flat,
    /// Not at all.
    Skip,
}

/// Where footnotes are read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FootnoteMode {
    /// Where referenced (a no-op in star; implemented here).
    #[default]
    Inline,
    /// At the end of the section.
    Deferred,
    /// Not at all.
    Skip,
}

/// Text normalization settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NormalizationSettings {
    /// Speak math notation.
    pub math: bool,
    /// How explicit spoken math is: `low` ("a over b"), `normal` (the
    /// default, ClearSpeak style: "the fraction with numerator ... and
    /// denominator ..."), or `high` (adds end markers such as "end
    /// fraction").
    pub math_verbosity: Verbosity,
    /// The character written around ASCIIMath, usually a backtick
    /// (`` asciimath_delimiter = "`" ``). Unset, the default, reads no
    /// ASCIIMath, because in Markdown a backtick marks code.
    pub asciimath_delimiter: Option<char>,
    /// Expand abbreviations.
    pub abbreviations: bool,
    /// User abbreviation expansions, `"abbrev." = "expansion"`.
    pub abbrev_expansions: BTreeMap<String, String>,
    /// Numbers, dates, times, and currency to words.
    pub numbers: bool,
    /// Apply the pronunciation lexicon.
    pub use_pronunciations: bool,
    /// Pronunciation lexicon, `term = "spoken form"`.
    pub pronunciations: BTreeMap<String, String>,
    /// Table narration.
    pub table_mode: TableMode,
    /// Footnote narration.
    pub footnote_mode: FootnoteMode,
    /// `[normalization.community_lexicon]`: the IBMTTS community
    /// pronunciation dictionaries applied as a lexicon, for engines that do
    /// not normalize natively (Eloquence loads them itself).
    pub community_lexicon: CommunityLexiconSettings,
    /// `[normalization.medical_lexicon]`: drug names, clinical terms and
    /// safe dosing abbreviations respelled for reading aloud, with the
    /// user's own overlay file.
    pub medical_lexicon: MedicalLexiconSettings,
    /// Unknown keys, preserved.
    #[serde(flatten)]
    pub extra: toml::Table,
}

/// `[normalization.medical_lexicon]`. The app maps it onto the speech
/// service's `MedicalLexiconConfig`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MedicalLexiconSettings {
    /// Apply the lexicon (off by default).
    pub enabled: bool,
    /// The user's overlay file (`term = "spoken form"` lines), whose
    /// entries win over the bundled ones; unset reads
    /// `medical-lexicon.toml` in the configuration folder, if it exists.
    pub overlay: Option<PathBuf>,
    /// Unknown keys, preserved.
    #[serde(flatten)]
    pub extra: toml::Table,
}

/// `[normalization.community_lexicon]`. The app maps it onto the speech
/// service's `CommunityLexiconConfig`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CommunityLexiconSettings {
    /// Apply the lexicon (off by default).
    pub enabled: bool,
    /// Directory holding the `.dic` files; unset searches beside the
    /// program and `TEXTWEAVER_ECI_DICTIONARIES`.
    pub dir: Option<PathBuf>,
    /// ECI's three-letter language code in the file names: `ENU` (US
    /// English, the default) or `DEU` (German).
    pub language: String,
    /// Unknown keys, preserved.
    #[serde(flatten)]
    pub extra: toml::Table,
}

impl Default for CommunityLexiconSettings {
    fn default() -> Self {
        CommunityLexiconSettings {
            enabled: false,
            dir: None,
            language: "ENU".to_owned(),
            extra: toml::Table::new(),
        }
    }
}

/// The audio format Export audio offers first, and the one `tw
/// export-audio` writes when the output name has no extension (`[export]
/// audio_format`). Each value is the format's file extension.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AudioExportFormat {
    /// FLAC (`.flac`), lossless; first in the list, as before the setting.
    #[default]
    Flac,
    /// MP3 (`.mp3`).
    Mp3,
    /// Ogg Opus (`.opus`), the smallest, made for speech.
    Opus,
    /// Ogg Vorbis (`.ogg`).
    Ogg,
    /// WAV (`.wav`).
    Wav,
    /// An M4B audiobook (`.m4b`); needs ffmpeg.
    M4b,
    /// An MP4 video with captions (`.mp4`); needs ffmpeg.
    Mp4,
}

impl AudioExportFormat {
    /// The file extension, without the dot.
    pub fn extension(self) -> &'static str {
        match self {
            AudioExportFormat::Flac => "flac",
            AudioExportFormat::Mp3 => "mp3",
            AudioExportFormat::Opus => "opus",
            AudioExportFormat::Ogg => "ogg",
            AudioExportFormat::Wav => "wav",
            AudioExportFormat::M4b => "m4b",
            AudioExportFormat::Mp4 => "mp4",
        }
    }
}

/// Subtitle file format for audio export.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SubtitleFormat {
    /// SubRip (`.srt`), star's default.
    #[default]
    Srt,
    /// WebVTT (`.vtt`).
    Vtt,
    /// Advanced SubStation Alpha (`.ass`), always karaoke by outline.
    Ass,
}

impl SubtitleFormat {
    /// The file extension, without the dot.
    pub fn extension(self) -> &'static str {
        match self {
            SubtitleFormat::Srt => "srt",
            SubtitleFormat::Vtt => "vtt",
            SubtitleFormat::Ass => "ass",
        }
    }
}

/// How caption lines show the word being read (`[export]
/// subtitle_karaoke`). Every style is a shape, never a color alone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SubtitleKaraoke {
    /// Plain caption lines.
    #[default]
    Off,
    /// WebVTT timestamp tags, spoken words underlined.
    Tags,
    /// A cue per word, the line with that word in bold and underline.
    Lines,
}

/// `[export]`: audio export (`tw export-audio`), star's `subtitle_format`,
/// `subtitle_word_level`, and `export_subtitles_with_audio`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ExportSettings {
    /// The audio format offered first, and written when `tw export-audio`
    /// is given a name without an extension.
    pub audio_format: AudioExportFormat,
    /// Subtitle format when subtitles are written without a file name.
    pub subtitle_format: SubtitleFormat,
    /// One subtitle cue per word instead of caption lines.
    pub subtitle_word_level: bool,
    /// Always write subtitles beside exported audio (star's
    /// `export_subtitles_with_audio`), named like the audio file with the
    /// subtitle format's extension.
    pub subtitles_with_audio: bool,
    /// Karaoke in subtitle lines: off, WebVTT timestamp tags, or a cue per
    /// word.
    pub subtitle_karaoke: SubtitleKaraoke,
    /// Also write a WebVTT chapters file (`NAME.chapters.vtt`) beside the
    /// subtitles or the audio.
    pub subtitle_chapters: bool,
    /// Unknown keys, preserved.
    #[serde(flatten)]
    pub extra: toml::Table,
}

impl Default for NormalizationSettings {
    fn default() -> Self {
        NormalizationSettings {
            math: true,
            math_verbosity: Verbosity::Normal,
            asciimath_delimiter: None,
            abbreviations: true,
            abbrev_expansions: BTreeMap::new(),
            numbers: true,
            use_pronunciations: true,
            pronunciations: BTreeMap::new(),
            table_mode: TableMode::default(),
            footnote_mode: FootnoteMode::default(),
            community_lexicon: CommunityLexiconSettings::default(),
            medical_lexicon: MedicalLexiconSettings::default(),
            extra: toml::Table::new(),
        }
    }
}

/// Reading and navigation settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReadingSettings {
    /// Restore the saved position when a document opens.
    pub auto_resume: bool,
    /// Back/forward history capacity.
    pub nav_history_size: usize,
    /// Navigation wraps around the document ends.
    pub wrap_navigation: bool,
    /// Cursor follows the spoken word.
    pub cursor_follows_speech: bool,
    /// Citations (`[@doe2020, p. 12]`) in continuous reading: skipped
    /// (`off`, the default) or said in words (`words`: "Doe and Roe, 2020,
    /// page 12"). Word moves and the link address key say them in words
    /// either way.
    pub citations: CitationReading,
    /// Recognize the text of scanned pages and pictures (OCR; ADR-0026).
    pub ocr: bool,
    /// The language of scanned text: Tesseract codes (`fra`, `deu+eng`)
    /// or language tags (`fr`); empty means the document's own language,
    /// else English.
    pub ocr_lang: String,
    /// Which OCR engine reads scanned pages.
    pub ocr_engine: OcrEngine,
    /// Which engine speaks math: textweaver's own (`builtin`, the default)
    /// or MathCAT (`mathcat` for ClearSpeak, `mathcat_simplespeak`) in
    /// builds with MathCAT (ADR-0029).
    pub math_engine: MathEngine,
    /// How math looks in the reading view: its source (`source`, the
    /// default: `$x^2$`), or Unicode (`unicode`: `x²`, `√2`, `1⁄2`), as
    /// star showed it. Speech and edit mode always use the source.
    pub math_display: MathDisplay,
    /// How tracked changes in Word, OpenDocument, and RTF files are read
    /// (W4c2): `auto` says them in place at high verbosity and reads the
    /// final text otherwise; `marked` always says them; `final` never.
    pub revisions: RevisionReading,
    /// Where continuous reading stops by itself: never (`off`, the
    /// default), at the next heading of any level (`heading`), or at the
    /// next chapter (`chapter`: a section break, else a level 1 heading).
    /// It says "End of section." and reading goes on from the heading.
    pub stop_at: StopAt,
    /// The reading timer: continuous reading stops at the end of the
    /// sentence once it has read this many minutes, and says so. 0, the
    /// default, is off.
    pub stop_after_minutes: u16,
    /// Recall prompts: where continuous reading stops at a section end,
    /// it asks the reader to say what they remember from the section
    /// before going on. With `stop_at` off, reading stops at the next
    /// heading for them. Off by default.
    pub recall_prompts: bool,
    /// What reads a DAISY book that has recorded audio: its recording
    /// (`auto`, the default: the narration plays where the book has it,
    /// with the highlight following, and speech reads the rest), or speech
    /// only (`speech`).
    pub book_audio: BookAudio,
    /// What happens when continuous reading reaches the end of a document
    /// and the reading queue has another: nothing (`stop`, the default),
    /// a question naming it (`ask`: "Next: Week 4. Enter to read."), or
    /// the next document opens and is read (`next`). A document is never
    /// started unless this is `next` or the reader asks for it.
    pub after_end: AfterEnd,
    /// Read Obsidian comments (`%%...%%`) in Markdown notes. Off, the
    /// default, leaves them out, as Obsidian's reading view does; their
    /// `%%` marks are never read. What is exported from the reader follows
    /// the same choice.
    pub read_comments: bool,
    /// Unknown keys, preserved.
    #[serde(flatten)]
    pub extra: toml::Table,
}

/// `[reading] book_audio`: what reads a DAISY book with recorded audio.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BookAudio {
    /// The recording where the book has one, speech elsewhere.
    #[default]
    Auto,
    /// Speech only.
    Speech,
}

/// `[reading] after_end`: what follows the end of a document when the
/// reading queue has another.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AfterEnd {
    /// Reading stops; the queue waits.
    #[default]
    Stop,
    /// Reading stops and names the next document; the read key opens and
    /// reads it.
    Ask,
    /// The next document opens and is read.
    Next,
}

/// `[reading] stop_at`: where continuous reading stops by itself.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StopAt {
    /// Reading goes on to the end of the document.
    #[default]
    Off,
    /// Reading stops at the next heading of any level.
    Heading,
    /// Reading stops at the next chapter: a section break when the
    /// document has them, else a level 1 heading.
    Chapter,
}

/// `[reading] ocr_engine`: which engine recognizes scanned pages.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OcrEngine {
    /// ocrs (in process) for English, Tesseract for other languages.
    #[default]
    Auto,
    /// Always ocrs.
    Ocrs,
    /// Always Tesseract.
    Tesseract,
    /// PaddleOCR's Latin model (experimental).
    Paddle,
}

impl Default for ReadingSettings {
    fn default() -> Self {
        ReadingSettings {
            auto_resume: true,
            nav_history_size: 50,
            wrap_navigation: false,
            cursor_follows_speech: true,
            citations: CitationReading::Off,
            ocr: true,
            ocr_lang: String::new(),
            ocr_engine: OcrEngine::Auto,
            math_engine: MathEngine::Builtin,
            math_display: MathDisplay::Source,
            revisions: RevisionReading::Auto,
            stop_at: StopAt::Off,
            stop_after_minutes: 0,
            recall_prompts: false,
            book_audio: BookAudio::Auto,
            after_end: AfterEnd::Stop,
            read_comments: false,
            extra: toml::Table::new(),
        }
    }
}

/// `[reading] math_engine`: which engine speaks math (ADR-0029).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MathEngine {
    /// textweaver's own math speech (ClearSpeak-style English, ADR-0018).
    #[default]
    #[serde(rename = "builtin")]
    Builtin,
    /// MathCAT in ClearSpeak, in the document's language. Needs a build
    /// with MathCAT; otherwise textweaver's own speech is used.
    #[serde(rename = "mathcat")]
    MathCat,
    /// MathCAT in SimpleSpeak.
    #[serde(rename = "mathcat_simplespeak")]
    MathCatSimpleSpeak,
}

/// `[reading] math_display`: how math looks in the reading view (W4g).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MathDisplay {
    /// The source as written (`$x^2$`).
    #[default]
    Source,
    /// One line of Unicode (`x²`, `√2`, `1⁄2`).
    Unicode,
}

/// `[reading] revisions`: how tracked changes are read (W4c2, ADR-0031).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RevisionReading {
    /// Said in place at high verbosity; the final text otherwise.
    #[default]
    Auto,
    /// Always said in place ("deleted by Ada Example: three").
    Marked,
    /// Never said: the final text only.
    Final,
}

/// `[reading] citations`: what continuous reading does with a citation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CitationReading {
    /// Skip citations: nothing is said for them.
    #[default]
    Off,
    /// Say each citation in words, from the reference library.
    Words,
}

/// `[preview] follow`: when the browser preview reloads by itself.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PreviewFollow {
    /// Never: textweaver says "Preview updated. Press F5 in the browser."
    /// after a save, because a reload moves the screen reader's place.
    #[default]
    Off,
    /// After each save.
    Save,
    /// After each save, and when typing pauses for `pane_delay_ms`.
    Typing,
}

/// The default pause before the preview follows typing, in milliseconds.
pub const PREVIEW_DELAY_MS: u32 = 300;
/// The shortest and longest pause before the preview follows typing.
pub const PREVIEW_DELAY_RANGE_MS: (u32, u32) = (100, 3000);

/// `[preview]`: the browser preview of the document (the palette's
/// `preview in browser`), and the pause the preview pane shares with it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PreviewSettings {
    /// When the page in the browser reloads by itself, through a small
    /// server on this computer only (127.0.0.1, with a secret in the
    /// address): off (the default), after each save, or as you type.
    /// Replaces `auto_reload` and `live`, which still load (see
    /// [`migrate_preview_follow`]).
    pub follow: PreviewFollow,
    /// The window's preview pane: in edit mode, the document as the
    /// reading view draws it, beside the editor. Off by default: it costs
    /// screen space, and a reader who wants it turns it on once.
    pub pane: bool,
    /// How long typing must pause before a preview that follows typing is
    /// rewritten, in milliseconds (100 to 3000; 300 by default). The
    /// preview pane uses the same pause.
    pub pane_delay_ms: u32,
    /// Folders whose documents keep their raw HTML, scripts included, in
    /// the browser preview. Every other preview is cleaned: scripts, event
    /// handlers, and other unsafe markup are left out, because a page
    /// served from this computer could read the files beside the
    /// document. Empty (the default) trusts no folder; a folder trusts
    /// the folders inside it. A machine setting: never synced.
    pub trusted_folders: Vec<PathBuf>,
    /// Unknown keys, preserved.
    #[serde(flatten)]
    pub extra: toml::Table,
}

impl Default for PreviewSettings {
    fn default() -> Self {
        Self {
            follow: PreviewFollow::Off,
            pane: false,
            pane_delay_ms: PREVIEW_DELAY_MS,
            trusted_folders: Vec::new(),
            extra: toml::Table::new(),
        }
    }
}

/// Turns the old `[preview] auto_reload` and `live` into `follow`, in a
/// parsed `settings.toml` or an import: `auto_reload = true` is `"save"`,
/// and with `live = true` too, `"typing"`. The old keys are removed, so
/// the next save writes only `follow`; a `follow` already set wins.
/// Returns whether an old key was found.
pub fn migrate_preview_follow(table: &mut toml::Table) -> bool {
    let Some(preview) = table.get_mut("preview").and_then(toml::Value::as_table_mut) else {
        return false;
    };
    let auto_reload = preview.remove("auto_reload");
    let live = preview.remove("live");
    if auto_reload.is_none() && live.is_none() {
        return false;
    }
    let on = |v: &Option<toml::Value>| v.as_ref().and_then(toml::Value::as_bool) == Some(true);
    let follow = match (on(&auto_reload), on(&live)) {
        (false, _) => "off",
        (true, false) => "save",
        (true, true) => "typing",
    };
    preview
        .entry("follow")
        .or_insert_with(|| toml::Value::String(follow.into()));
    true
}

/// Display settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DisplaySettings {
    /// Theme name (Galaxy by default; see `docs/themes.md`).
    pub theme: String,
    /// Follow the system's light, dark, or high-contrast setting at startup
    /// (star's `follow_os_theme`), unless a theme was chosen explicitly.
    pub follow_os_theme: bool,
    /// Set when the user picked a theme; stops following the system.
    pub theme_explicit: bool,
    /// Wrap width in columns; 0 is the terminal width.
    pub wrap_width: u16,
    /// The window's line length in characters, 25 to 90 (66 by default);
    /// 0 fills the window. The window and the HTML export only: the
    /// terminal keeps `wrap_width`.
    pub measure: u16,
    /// Tab width.
    pub tab_width: u8,
    /// Show line numbers.
    pub show_line_numbers: bool,
    /// Context lines kept above and below the cursor.
    pub scroll_margin: u16,
    /// The terminal reader's key hints line: `auto` (shown when
    /// self-voicing, hidden in screen-reader and hybrid modes, where the
    /// Braille display reads the screen), `on`, or `off`.
    pub hints: HintsLine,
    /// Unknown keys, preserved.
    #[serde(flatten)]
    pub extra: toml::Table,
}

impl Default for DisplaySettings {
    fn default() -> Self {
        DisplaySettings {
            theme: "galaxy".into(),
            follow_os_theme: true,
            theme_explicit: false,
            wrap_width: 0,
            measure: 66,
            tab_width: 4,
            show_line_numbers: false,
            scroll_margin: 3,
            hints: HintsLine::default(),
            extra: toml::Table::new(),
        }
    }
}

/// Editing settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EditingSettings {
    /// Write recovery snapshots and offer them at startup.
    pub autosave_recovery: bool,
    /// Seconds between snapshots while dirty (star 20).
    pub autosave_interval_secs: u32,
    /// Speak each typed character.
    pub echo_characters: bool,
    /// Speak each completed word.
    pub echo_words: bool,
    /// Speak deleted text.
    pub echo_deletions: bool,
    /// Speak the line when the cursor moves between lines.
    pub echo_lines_on_move: bool,
    /// Most undo steps kept while editing; the oldest are forgotten first
    /// (at least 1).
    pub undo_steps: usize,
    /// Most memory the undo history may use, in megabytes (at least 1).
    pub undo_memory_mb: usize,
    /// Unknown keys, preserved.
    #[serde(flatten)]
    pub extra: toml::Table,
}

impl Default for EditingSettings {
    fn default() -> Self {
        EditingSettings {
            autosave_recovery: true,
            autosave_interval_secs: 20,
            echo_characters: true,
            echo_words: true,
            echo_deletions: true,
            echo_lines_on_move: true,
            undo_steps: 1000,
            undo_memory_mb: 50,
            extra: toml::Table::new(),
        }
    }
}

/// Authoring settings: who textweaver says wrote what it adds to a
/// document.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AuthoringSettings {
    /// The name written as the author of comments, replies, and changes
    /// saved to Word files (empty: "textweaver"), and into new documents
    /// made from a template (their front matter's `author`; empty leaves
    /// it blank). Never taken from the computer or the account. Was
    /// `[editing] author`, which still loads.
    pub author: String,
    /// Edits saved from edit mode into a Word file are written as tracked
    /// changes (`w:ins`, `w:del`) with [`author`](Self::author) and the
    /// time, for a reviewer in Word (task B1-t3). Off: a Word file's edits
    /// are saved as Markdown under a new name, as before.
    pub track_changes: bool,
    /// Unknown keys, preserved.
    #[serde(flatten)]
    pub extra: toml::Table,
}

/// Library settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LibrarySettings {
    /// Maximum recent files.
    pub recent_limit: usize,
    /// Library folders.
    pub folders: Vec<PathBuf>,
    /// Unknown keys, preserved.
    #[serde(flatten)]
    pub extra: toml::Table,
}

impl Default for LibrarySettings {
    fn default() -> Self {
        LibrarySettings {
            recent_limit: 20,
            folders: Vec::new(),
            extra: toml::Table::new(),
        }
    }
}

/// Keyboard settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeyboardSettings {
    /// Single-key shortcuts (browse keys such as `.` and `a`). Off means
    /// printable keys and Space never trigger commands, so dictation,
    /// speech recognition, and switch keyboards cannot set them off by
    /// accident (WCAG 2.1.4). The app passes this to
    /// `Keymap::set_character_keys`.
    pub character_keys: bool,
    /// The set of default keys to start from: `default`, the quick
    /// navigation keys of NVDA's and JAWS's browse mode, or `classic`,
    /// textweaver's earlier keys (`textweaver_keymap::Preset`).
    /// `screen-reader`, the old name of the default, still reads.
    /// `keymap.toml` applies on top.
    pub preset: KeymapPreset,
    /// How the terminal recognises the digit keys `1` to `6` (heading
    /// levels) where it gets only the typed character: `auto` knows the
    /// shifted digits of the US, UK, German, Spanish, Nordic, and Italian
    /// layouts; `azerty` is for French keyboards. On Windows the digit key
    /// itself is read, whatever this says.
    pub digit_row: DigitRow,
    /// Unknown keys, preserved.
    #[serde(flatten)]
    pub extra: toml::Table,
}

impl Default for KeyboardSettings {
    fn default() -> Self {
        KeyboardSettings {
            character_keys: true,
            preset: KeymapPreset::Default,
            digit_row: DigitRow::Auto,
            extra: toml::Table::new(),
        }
    }
}

/// `[keyboard] preset`: the set of default keys to start from (the app
/// maps it to `textweaver_keymap::Preset`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum KeymapPreset {
    /// NVDA and JAWS browse-mode quick navigation. `screen-reader`, the
    /// Phase 2 preset that became the default, reads as this.
    #[default]
    #[serde(alias = "screen-reader")]
    Default,
    /// textweaver's earlier single keys.
    Classic,
}

/// `[keyboard] digit_row` (the app maps it to
/// `textweaver_keymap::digits::DigitRow`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DigitRow {
    /// Digits without Shift (US, UK, German, Spanish, Nordic, Italian).
    #[default]
    Auto,
    /// French AZERTY: digits with Shift.
    Azerty,
}

/// `[accessibility] mode` (the app maps it to `textweaver_a11y::AccessMode`,
/// which holds the routing rules).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AccessMode {
    /// textweaver speaks everything.
    #[default]
    SelfVoicing,
    /// textweaver is silent; a screen reader reads the status line.
    ScreenReader,
    /// textweaver reads documents aloud; a screen reader speaks the rest.
    Hybrid,
}

/// `[accessibility] interface_announcements`: how much textweaver says
/// about itself (dialogs, progress, hints, routine confirmations); the app
/// maps it to `textweaver_a11y::InterfaceLevel`. Errors and answers to the
/// user's questions are always said.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum InterfaceAnnouncements {
    /// Follows the accessibility mode: minimal with a screen reader
    /// (screen-reader and hybrid modes), normal when self-voicing.
    #[default]
    Auto,
    /// Only errors, questions, and answers.
    Off,
    /// Also the results of commands.
    Minimal,
    /// Also routine confirmations, dialogs, progress, and tips.
    Normal,
    /// Also hints and counts.
    Full,
}

/// `[accessibility] say_all`: continuous reading in screen-reader mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SayAll {
    /// A sentence at a time on the status line.
    #[default]
    Screen,
    /// textweaver's own voice.
    Voice,
}

/// `[accessibility] quiet_screen`: keep the screen still while textweaver
/// reads aloud. Written as `true` or `false`; left out, it follows the mode
/// (on in hybrid mode, off in the others).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum QuietScreen {
    /// On in hybrid mode, off in the others.
    #[default]
    Auto,
    /// Always on.
    On,
    /// Always off.
    Off,
}

impl QuietScreen {
    /// Whether the screen keeps still, in hybrid mode or not.
    pub fn resolve(self, hybrid: bool) -> bool {
        match self {
            QuietScreen::Auto => hybrid,
            QuietScreen::On => true,
            QuietScreen::Off => false,
        }
    }
}

impl From<bool> for QuietScreen {
    fn from(on: bool) -> Self {
        if on {
            QuietScreen::On
        } else {
            QuietScreen::Off
        }
    }
}

impl Serialize for QuietScreen {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            QuietScreen::Auto => s.serialize_str("auto"),
            QuietScreen::On => s.serialize_bool(true),
            QuietScreen::Off => s.serialize_bool(false),
        }
    }
}

impl<'de> Deserialize<'de> for QuietScreen {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Raw {
            Bool(bool),
            Text(String),
        }
        match Raw::deserialize(d)? {
            Raw::Bool(b) => Ok(b.into()),
            Raw::Text(t) => match t.trim().to_ascii_lowercase().as_str() {
                "auto" | "" => Ok(QuietScreen::Auto),
                "on" | "true" | "yes" => Ok(QuietScreen::On),
                "off" | "false" | "no" => Ok(QuietScreen::Off),
                _ => Err(serde::de::Error::custom("expected true, false, or auto")),
            },
        }
    }
}

/// `[accessibility] cursor`: where the terminal's cursor waits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CursorPlacement {
    /// On the spoken word, the caret, or the chosen item.
    #[default]
    Follow,
    /// On the status line.
    Status,
}

/// `[accessibility]`: sharing the work with a screen reader
/// (`textweaver_a11y::mode`, `docs/screen-readers.md`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AccessibilitySettings {
    /// `self-voicing` (textweaver speaks everything), `screen-reader`
    /// (textweaver is silent and the screen reader reads the status line),
    /// or `hybrid` (textweaver reads documents aloud; the screen reader
    /// speaks messages, typing, and caret moves).
    pub mode: AccessMode,
    /// Continuous reading in screen-reader mode: `screen` moves a sentence
    /// at a time and puts each on the status line; `voice` reads with
    /// textweaver's voice.
    pub say_all: SayAll,
    /// While textweaver reads aloud, keep the screen still: the title
    /// line's position stops updating and the text being read is not copied
    /// to the status line, so a screen reader has nothing to chatter about.
    /// Left out (`auto`), on in hybrid mode and off in the others.
    pub quiet_screen: QuietScreen,
    /// Where the terminal's cursor waits: `follow` (the spoken word, the
    /// caret, the chosen item) or `status` (the status line, so "read
    /// current line" repeats the last message).
    pub cursor: CursorPlacement,
    /// Set once textweaver has found a screen reader at startup and switched
    /// to hybrid mode, which it does only while the mode was never chosen.
    pub hybrid_offered: bool,
    /// How much textweaver announces about itself: `auto` (follows the
    /// mode), `off`, `minimal`, `normal`, or `full`.
    pub interface_announcements: InterfaceAnnouncements,
    /// Unknown keys, preserved.
    #[serde(flatten)]
    pub extra: toml::Table,
}

impl Default for AccessibilitySettings {
    fn default() -> Self {
        AccessibilitySettings {
            mode: AccessMode::default(),
            say_all: SayAll::default(),
            quiet_screen: QuietScreen::Auto,
            cursor: CursorPlacement::default(),
            hybrid_offered: false,
            interface_announcements: InterfaceAnnouncements::default(),
            extra: toml::Table::new(),
        }
    }
}

/// `[reading_aids]`: RSVP, bionic reading, text spacing, fonts, the
/// reading ruler, and syllable splitting (ADR-0022). The option types are
/// the saved forms in [`crate::reading_aids`]; `textweaver-aids` converts
/// them into its working types, so every frontend reads the same values.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReadingAidsSettings {
    /// `[reading_aids.rsvp]`: rate, pauses, context words, position.
    pub rsvp: crate::reading_aids::RsvpSettings,
    /// Bionic reading on (off by default).
    pub bionic: bool,
    /// `[reading_aids.bionic_options]`: ratio and what to skip.
    pub bionic_options: crate::reading_aids::BionicOptions,
    /// `[reading_aids.spacing]`: line height, paragraph, letter, and word
    /// spacing in multiples of the font size (the terminal shows the
    /// nearest whole rows and spaces).
    pub spacing: crate::reading_aids::TextSpacing,
    /// `[reading_aids.font]`: family, size, and weight (the GUI's).
    pub font: crate::reading_aids::FontSettings,
    /// `[reading_aids.ruler]`: off, current line, or ruler.
    pub ruler: crate::reading_aids::RulerSettings,
    /// Syllable splitting on (off by default): words are drawn split with
    /// a middle dot; speech and positions use the text as it is.
    pub syllables: bool,
    /// Mark difficult words (rare in SCOWL) with an underline, and name
    /// them on word moves at high verbosity (off by default).
    pub difficult_words: bool,
    /// `[reading_aids.syllable_options]`.
    pub syllable_options: crate::reading_aids::SyllableOptions,
    /// With difficult words marked and high verbosity, a word move onto a
    /// difficult word also says its first definition from the dictionary
    /// (off by default; ADR-0037).
    pub difficult_definitions: bool,
    /// Unknown keys, preserved.
    #[serde(flatten)]
    pub extra: toml::Table,
}

/// `[lexicon]`: define word (`textweaver-lexicon`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LexiconSettings {
    /// Your own glossary, looked up before the dictionary: a JSON file in
    /// star's custom dictionary format, or a text file of `term:
    /// definition` lines. Unset uses `glossary.txt` or `glossary.json` in
    /// the configuration folder when there is one.
    pub glossary: Option<PathBuf>,
    /// The dictionary data file (`lexicon-en.twlex`); unset looks beside
    /// the program and in the data folder.
    pub data_file: Option<PathBuf>,
    /// Unknown keys, preserved.
    #[serde(flatten)]
    pub extra: toml::Table,
}

/// `[stats]`: reading statistics (time read, furthest point, sessions),
/// kept in `stats.json` in the state folder.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StatsSettings {
    /// Keep reading statistics. On by default; off stops recording (what
    /// is recorded stays until `tw stats clear`).
    pub enabled: bool,
    /// Unknown keys, preserved.
    #[serde(flatten)]
    pub extra: toml::Table,
}

impl Default for StatsSettings {
    fn default() -> Self {
        StatsSettings {
            enabled: true,
            extra: toml::Table::new(),
        }
    }
}

/// `[dictation]`: voice typing in edit mode (ADR-0042).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DictationSettings {
    /// Speak the dictated words with textweaver's own voice while the
    /// microphone is open. Off (the default), they are shown on the status
    /// line as they come and spoken at each pause, so the microphone does
    /// not hear the voice.
    pub speak_while_recording: bool,
    /// The in-process Whisper model's folder (encoder, decoder,
    /// `tokenizer.json`). Not set: the folder of the model chosen in
    /// `model`, in the data folder (`whisper/rten/base.en`).
    pub model_dir: Option<PathBuf>,
    /// The Whisper model dictation uses when `model_dir` is not set: an
    /// optional component's id (`whisper-base.en`, the default, or
    /// `whisper-small.en`). Empty means the default.
    pub model: String,
    /// Unknown keys, preserved.
    #[serde(flatten)]
    pub extra: toml::Table,
}

impl Default for DictationSettings {
    fn default() -> Self {
        DictationSettings {
            speak_while_recording: false,
            model_dir: None,
            model: "whisper-base.en".to_owned(),
            extra: toml::Table::new(),
        }
    }
}

/// `[components]`: optional components (models, fonts, voices) and where
/// they come from (W8a-d).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ComponentsSettings {
    /// Where your own components come from first: a GitHub repository
    /// written `owner/name` (its releases hold the files, and a release
    /// tagged `manifest` its `components.toml`), or a folder on this
    /// computer (a clone, or a memory stick) read with no sign-in. Empty:
    /// none. Never holds a password or token.
    pub source: String,
    /// A mirror tried before the public sources: an `https:` address or a
    /// folder on this computer, holding each component's files under its
    /// id. Empty: public sources only. `TEXTWEAVER_COMPONENTS_MIRROR` wins
    /// over it. Never holds a password or token.
    pub mirror: String,
    /// The first-run list of optional components has been shown (it is
    /// shown once).
    pub chooser_shown: bool,
    /// Unknown keys, preserved.
    #[serde(flatten)]
    pub extra: toml::Table,
}

/// `[updates]`: whether textweaver checks GitHub for a newer release
/// (B1-u1). Asked once on the first run; nothing is checked until the
/// answer is yes.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UpdatesSettings {
    /// Check for a newer release at most once a day, at start, and ask
    /// before downloading it. Off until the first-run question is
    /// answered yes.
    pub check: bool,
    /// The first-run question about updates was asked.
    pub asked: bool,
    /// When the last automatic check ran, in seconds since 1970 (0:
    /// never).
    pub last_check: u64,
    /// The release the reader said no to; it is not offered again, only a
    /// newer one is.
    pub declined: String,
    /// Unknown keys, preserved.
    #[serde(flatten)]
    pub extra: toml::Table,
}

/// `[summary]`: extractive summaries, `tw summarize` and the Summarize
/// command (ADR-0037).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SummarySettings {
    /// How many sentences a summary has, 1 to 50 (5 by default).
    pub sentences: usize,
    /// Unknown keys, preserved.
    #[serde(flatten)]
    pub extra: toml::Table,
}

impl SummarySettings {
    /// The most sentences a summary may have.
    pub const MAX_SENTENCES: usize = 50;
}

impl Default for SummarySettings {
    fn default() -> Self {
        SummarySettings {
            sentences: 5,
            extra: toml::Table::new(),
        }
    }
}

/// `[interface]`: the language of textweaver's own words (messages,
/// lists, and help), not of documents.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct InterfaceSettings {
    /// A language tag such as `en` or `es`. English, Spanish, French,
    /// German, Portuguese, and Arabic are built in; `en-XA` and `ar-XB`
    /// are test languages (accented, and right to left). A
    /// `<language>.ftl` file in the `locales` folder of the configuration
    /// folder adds a language or goes over a built-in one.
    pub language: String,
    /// Whether the terminal reader reorders right-to-left text for display
    /// (Wave 4, W4d): `auto` does it where the terminal does not,
    /// `on` always, `off` never. The text itself, speech, and the
    /// screen reader always get it in logical order.
    pub rtl: RtlDisplay,
    /// The settings changed last on the settings screen, newest first (at
    /// most five, as dotted paths): listed at the top of the screen. Kept
    /// by textweaver.
    pub recent_settings: Vec<String>,
    /// Unknown keys, preserved.
    #[serde(flatten)]
    pub extra: toml::Table,
}

impl Default for InterfaceSettings {
    fn default() -> Self {
        InterfaceSettings {
            language: "en".into(),
            rtl: RtlDisplay::Auto,
            recent_settings: Vec::new(),
            extra: toml::Table::new(),
        }
    }
}

/// `[display] hints`: whether the terminal reader shows its key hints
/// line at the bottom of the screen. A prompt still uses that line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HintsLine {
    /// Shown when self-voicing; hidden in screen-reader and hybrid modes,
    /// where the Braille display and the screen reader read the screen
    /// and F1, the keyboard list and the menus name the keys.
    #[default]
    Auto,
    /// Always shown.
    On,
    /// Never shown.
    Off,
}

/// Whether right-to-left text is reordered for display in the terminal
/// (`[interface] rtl`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RtlDisplay {
    /// Reorder where the terminal does not do it itself: not in VTE
    /// terminals (GNOME Terminal and others), Konsole, mlterm, or macOS
    /// Terminal, which reorder on their own.
    #[default]
    Auto,
    /// Always reorder.
    On,
    /// Never reorder.
    Off,
}

/// How the windowed reader's announcements reach the screen reader
/// (`[gui] announce`, ADR-0028).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GuiAnnounce {
    /// A live region: each message is a new node the screen reader speaks
    /// (UI Automation's LiveRegionChanged, AT-SPI's Announcement).
    #[default]
    Live,
    /// UI Automation Notification events (Windows only; elsewhere the
    /// live region is used).
    Uia,
}

/// The header's buttons by default (`[gui] header_buttons`), as command
/// ids: Open, Font, Settings and Commands. The app's `buttons` module
/// turns them into commands for the window and the settings.
pub const DEFAULT_HEADER_BUTTONS: &[&str] = &["open", "choose_font", "settings", "command_palette"];

/// The toolbar's buttons by default (`[gui] toolbar_buttons`), as command
/// ids: Play, Stop, the previous and next paragraph (the owner's choice
/// for beta 1, over sentences), Edit (on the toolbar since beta 3, the
/// owner's choice, directly before Start dictation in edit mode), Slower
/// and Faster.
pub const DEFAULT_TOOLBAR_BUTTONS: &[&str] = &[
    "play_pause",
    "stop",
    "previous_paragraph",
    "next_paragraph",
    "toggle_edit_mode",
    "rate_down",
    "rate_up",
];

/// `[gui]`: settings only the windowed reader (`textweaver-xilem`) reads.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GuiSettings {
    /// Show the header, the bar of Open, Font, Settings and
    /// Commands (Wave 9, W9b-n). On by default; the View menu turns it
    /// off, and every command keeps its key and its menu item.
    pub header: bool,
    /// Show the toolbar, the bar of Play, Stop, the reading buttons and Edit
    /// (Wave 9, W9b-n). On by default, like the header.
    pub toolbar: bool,
    /// The header's buttons, in order, as command ids (B1-cb):
    /// [`DEFAULT_HEADER_BUTTONS`] by default. The app shows the ones it
    /// knows; an id from an older or newer version is kept here but not
    /// shown, and a command already on a bar is not shown twice.
    pub header_buttons: Vec<String>,
    /// The toolbar's buttons, in order, as command ids (B1-cb):
    /// [`DEFAULT_TOOLBAR_BUTTONS`] by default. The terminal reader's key
    /// hints follow it too.
    pub toolbar_buttons: Vec<String>,
    /// How announcements reach the screen reader. The live region is the
    /// default, chosen in the owner's first screen reader session.
    pub announce: GuiAnnounce,
    /// Hide the menu bar until Alt or F10 shows it (W8a-m). On by default
    /// since alpha.9 (the owner's decision): Windows hides its menu bar;
    /// elsewhere it has no effect, so the default is the same everywhere
    /// and the generated reference does not depend on the system: Linux
    /// shows the menus only as the F10 list, and macOS keeps them at the
    /// top of the screen. A saved `false` is kept.
    pub auto_hide_menu: bool,
    /// Focus mode: the header, the toolbar, the status bar and the panel
    /// fade from view when the mouse has been still a few seconds, and
    /// come back when it moves. Visual only: the controls stay in the
    /// accessibility tree and the focus order, and keys never show them.
    /// Off by default; full screen does the same while it lasts.
    pub focus_mode: bool,
    /// Speak textweaver's messages with its own voice as well as sending
    /// them to the screen reader (Wave 9, W9b-f): for someone who reads by
    /// ear without a screen reader. Off by default; with it on, "textweaver
    /// reads aloud" also voices messages, typing and caret moves.
    pub speak_messages: bool,
    /// The panel beside the document (Wave 8d): none, the Contents (the
    /// headings), or the Notes. The window remembers the last one shown.
    pub sidebar: GuiSidebar,
    /// Where the window was and how big, on this computer (Wave 9, W9a-w):
    /// written when the window closes, used when it opens. A machine
    /// setting: it never syncs, because screens differ.
    pub window: Option<GuiWindow>,
    /// The version of textweaver the window last ran on this computer
    /// (B1-g2c): when it starts as a newer one, it says "Updated to" once
    /// and writes the new version here. A machine setting.
    pub last_version: Option<String>,
    /// The graphics API the window draws with (ADR-0028, "Memory"):
    /// `auto` (wgpu's own choice, the default), `vulkan`, `dx12`, `metal`
    /// or `gl`. Read at startup; `--graphics` wins for one run. A machine
    /// setting: graphics drivers differ.
    pub graphics: String,
    /// Unknown keys, preserved.
    #[serde(flatten)]
    pub extra: toml::Table,
}

impl Default for GuiSettings {
    fn default() -> Self {
        GuiSettings {
            header: true,
            toolbar: true,
            header_buttons: DEFAULT_HEADER_BUTTONS
                .iter()
                .map(|&s| s.to_owned())
                .collect(),
            toolbar_buttons: DEFAULT_TOOLBAR_BUTTONS
                .iter()
                .map(|&s| s.to_owned())
                .collect(),
            announce: GuiAnnounce::default(),
            auto_hide_menu: true,
            focus_mode: false,
            speak_messages: false,
            sidebar: GuiSidebar::default(),
            window: None,
            last_version: None,
            graphics: "auto".to_owned(),
            extra: toml::Table::new(),
        }
    }
}

/// `[gui.window]`: the window's place and size when it last closed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GuiWindow {
    /// The left edge of the window's frame, in screen pixels.
    pub x: i32,
    /// The top edge of the window's frame, in screen pixels.
    pub y: i32,
    /// The width of the window's content, in logical pixels (pixels at
    /// 100 percent scale).
    pub width: u32,
    /// The height of the window's content, in logical pixels.
    pub height: u32,
    /// The window filled the screen (maximized). The place and size are
    /// then the ones it had before.
    pub maximized: bool,
}

/// The panel the textweaver app shows beside the document (`[gui] sidebar`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GuiSidebar {
    /// No panel.
    #[default]
    Off,
    /// The Contents: the document's headings (or pages), as the outline
    /// lists them.
    Contents,
    /// The Notes: the document's notes, as the notes list shows them.
    Notes,
}

/// `[colors]`: the color of each reading aid and part of the screen, over
/// the theme's (Wave 6, W6u). Each is a color name (`blue`, `orange`,
/// `navy`), `#rrggbb`, or `theme` (the default) for the theme's own. The
/// word and sentence highlights stay in `[highlight]`. Every colored mark
/// keeps its cue that is not a color (an underline, bold, a symbol, or a
/// spoken word), whatever color is chosen.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ColorSettings {
    /// The reading ruler and the current-line band.
    pub ruler: String,
    /// The underline of difficult words.
    pub difficult_words: String,
    /// The marks between syllables.
    pub syllables: String,
    /// The underline of misspelled words.
    pub misspellings: String,
    /// The underline of Markdown lint and grammar problems.
    pub lint: String,
    /// The band behind search matches.
    pub find_match: String,
    /// The band behind selected text.
    pub selection: String,
    /// The focus outline and the focused item of a list.
    pub focus: String,
    /// Link text (always underlined as well).
    pub links: String,
    /// Heading text (always bold as well).
    pub headings: String,
    /// The status and title bars.
    pub status_bar: String,
    /// The band behind text with a note.
    pub notes: String,
    /// The band behind a bookmarked word.
    pub bookmarks: String,
    /// Unknown keys, preserved.
    #[serde(flatten)]
    pub extra: toml::Table,
}

impl Default for ColorSettings {
    fn default() -> Self {
        let theme = || "theme".to_owned();
        ColorSettings {
            ruler: theme(),
            difficult_words: theme(),
            syllables: theme(),
            misspellings: theme(),
            lint: theme(),
            find_match: theme(),
            selection: theme(),
            focus: theme(),
            links: theme(),
            headings: theme(),
            status_bar: theme(),
            notes: theme(),
            bookmarks: theme(),
            extra: toml::Table::new(),
        }
    }
}

/// `[sync] position_policy`: which place a document resumes at when
/// another computer has one too (ADR-0049). Replaces
/// `reading.sync_conflict_policy`, whose values `highest_progress` and
/// `manual` read as `furthest` and `ask`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PositionPolicy {
    /// The place set most recently, on any computer.
    #[default]
    Newest,
    /// The place furthest through the document.
    #[serde(alias = "highest_progress")]
    Furthest,
    /// Ask, naming the computer: "Lab at 42 percent. Go there? Y or N".
    #[serde(alias = "manual")]
    Ask,
}

impl PositionPolicy {
    /// The library sidecar's policy for the same choice.
    pub fn conflict_policy(self) -> ConflictPolicy {
        match self {
            PositionPolicy::Newest => ConflictPolicy::Newest,
            PositionPolicy::Furthest => ConflictPolicy::HighestProgress,
            PositionPolicy::Ask => ConflictPolicy::Manual,
        }
    }

    /// The policy for a library sidecar's policy (star's names).
    pub fn from_conflict_policy(p: ConflictPolicy) -> Self {
        match p {
            ConflictPolicy::Newest => PositionPolicy::Newest,
            ConflictPolicy::HighestProgress => PositionPolicy::Furthest,
            ConflictPolicy::Manual => PositionPolicy::Ask,
        }
    }
}

/// `[sync]`: syncing notes, highlights, bookmarks, places, reading
/// statistics, portable settings, profiles, key overrides, the word list,
/// the glossary and pronunciations, and favorite voices with other
/// computers through a folder the owner chooses (ADR-0049). Off until set
/// up. Each group has its own switch, all on by default; turning one off
/// stops that group only. Which settings are portable is
/// [`crate::sync_scope`]'s list.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SyncSettings {
    /// Sync on this computer.
    pub enabled: bool,
    /// The sync folder: one kept in step by Syncthing, a cloud folder, or a
    /// USB stick. Unset until sync is set up.
    pub folder: Option<PathBuf>,
    /// This computer's name in the sync folder and in messages ("laptop",
    /// "lab"); empty takes "Computer 1", "Computer 2", and so on, never the
    /// computer's own name.
    pub device_name: String,
    /// Sync the place in each document.
    pub places: bool,
    /// Sync notes.
    pub notes: bool,
    /// Sync highlights.
    pub highlights: bool,
    /// Sync bookmarks.
    pub bookmarks: bool,
    /// Sync reading statistics (each computer's time and sessions).
    pub statistics: bool,
    /// Sync the portable settings (rate, punctuation, theme, and the rest
    /// of [`crate::sync_scope`]'s portable list); machine settings never
    /// sync.
    pub settings: bool,
    /// Sync the profiles' definitions (which one is active stays here).
    pub profiles: bool,
    /// Sync key overrides (`keymap.toml`), each labeled with its system: a
    /// Mac's are kept but not used on Windows or Linux, and the reverse.
    pub key_overrides: bool,
    /// Sync the personal word list (`words.txt`).
    pub words: bool,
    /// Sync the glossary's entries and the pronunciations.
    pub glossary: bool,
    /// Sync favorite voices; one not on this computer is listed as such.
    pub favorite_voices: bool,
    /// Which place a document resumes at: the newest, the furthest, or ask.
    pub position_policy: PositionPolicy,
    /// Unknown keys, preserved.
    #[serde(flatten)]
    pub extra: toml::Table,
}

impl Default for SyncSettings {
    fn default() -> Self {
        SyncSettings {
            enabled: false,
            folder: None,
            device_name: String::new(),
            places: true,
            notes: true,
            highlights: true,
            bookmarks: true,
            statistics: true,
            settings: true,
            profiles: true,
            key_overrides: true,
            words: true,
            glossary: true,
            favorite_voices: true,
            position_policy: PositionPolicy::Newest,
            extra: toml::Table::new(),
        }
    }
}

/// `[braille] math_code`: the braille code math is written in (ADR-0036).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MathBrailleCode {
    /// The Nemeth Code, inside UEB text with the Nemeth switch indicators
    /// (BANA's guidance). The owner's choice and the default.
    #[default]
    Nemeth,
    /// Unified English Braille's own mathematics.
    Ueb,
}

/// `[braille] table_format`: how BRF files lay out tables (BANA's
/// Braille Formats, 2016, section 11).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BrailleTableFormat {
    /// One line per row, entries separated by semicolons.
    #[default]
    Linear,
    /// Each row a cell-5 heading, then each entry on its own line after
    /// its column heading (11.16).
    Listed,
    /// Each row's entries two cells further right, one per line (11.18);
    /// four columns at most, wider tables listed.
    Stairstep,
}

/// `[braille] brf_code`: the braille code BRF files are read in, when one
/// is opened and back-translated to print through liblouis.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BrfCode {
    /// Unified English Braille: books made since 2016.
    #[default]
    Ueb,
    /// English Braille American Edition: older American books.
    Ebae,
}

/// `[braille] grade`: uncontracted or contracted braille, for BRF files
/// and the app's Braille view.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BrailleGrade {
    /// Uncontracted Unified English Braille (grade 1), translated by
    /// textweaver itself. The default.
    #[default]
    Uncontracted,
    /// Contracted Unified English Braille (grade 2), through liblouis;
    /// uncontracted when liblouis is missing.
    Contracted,
}

/// The fewest and most cells `[braille] display_cells` takes.
pub const DISPLAY_CELLS_RANGE: (u16, u16) = (8, 120);

/// `[braille]`: braille output: BRF files and math braille on the
/// display, and the app's Braille view.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BrailleSettings {
    /// The code math is written in, in BRF files and while exploring a
    /// formula. Needs a build with MathCAT; otherwise math is written as
    /// its spoken words in uncontracted braille.
    pub math_code: MathBrailleCode,
    /// How tables are laid out in BRF files.
    pub table_format: BrailleTableFormat,
    /// The code BRF files are read in when opened.
    pub brf_code: BrfCode,
    /// Uncontracted or contracted braille, for BRF files and the Braille
    /// view.
    pub grade: BrailleGrade,
    /// Cells on the Braille display (40 by default): how many cells the
    /// Braille view shows at a time.
    pub display_cells: u16,
    /// The Braille view: the current line or sentence drawn as braille
    /// dots at the bottom of the app (off by default). Visual only.
    pub viewer: bool,
    /// The Braille view's print line: under each cell, the print letter or
    /// contraction it stands for (off by default).
    pub viewer_print_line: bool,
    /// The Braille view's cell outlines, so blank cells and spacing show
    /// (off by default).
    pub viewer_cell_outlines: bool,
    /// Unknown keys, preserved.
    #[serde(flatten)]
    pub extra: toml::Table,
}

impl Default for BrailleSettings {
    fn default() -> Self {
        BrailleSettings {
            math_code: MathBrailleCode::default(),
            table_format: BrailleTableFormat::default(),
            brf_code: BrfCode::default(),
            grade: BrailleGrade::default(),
            display_cells: 40,
            viewer: false,
            viewer_print_line: false,
            viewer_cell_outlines: false,
            extra: toml::Table::new(),
        }
    }
}

/// All settings, one TOML table per group.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// `[speech]`
    pub speech: SpeechSettings,
    /// `[highlight]`
    pub highlight: HighlightSettings,
    /// `[normalization]`
    pub normalization: NormalizationSettings,
    /// `[reading]`
    pub reading: ReadingSettings,
    /// `[display]`
    pub display: DisplaySettings,
    /// `[editing]`
    pub editing: EditingSettings,
    /// `[authoring]`
    pub authoring: AuthoringSettings,
    /// `[library]`
    pub library: LibrarySettings,
    /// `[keyboard]`
    pub keyboard: KeyboardSettings,
    /// `[accessibility]`
    pub accessibility: AccessibilitySettings,
    /// `[export]`
    pub export: ExportSettings,
    /// `[braille]`
    pub braille: BrailleSettings,
    /// `[reading_aids]`
    pub reading_aids: ReadingAidsSettings,
    /// `[preview]`
    pub preview: PreviewSettings,
    /// `[lexicon]`
    pub lexicon: LexiconSettings,
    /// `[stats]`
    pub stats: StatsSettings,
    /// `[summary]`
    pub summary: SummarySettings,
    /// `[dictation]`
    pub dictation: DictationSettings,
    /// `[interface]`
    pub interface: InterfaceSettings,
    /// `[gui]`
    pub gui: GuiSettings,
    /// `[colors]`
    pub colors: ColorSettings,
    /// `[sync]`
    pub sync: SyncSettings,
    /// `[components]`
    pub components: ComponentsSettings,
    /// `[updates]`
    pub updates: UpdatesSettings,
    /// `[live]`: live documents and their sources.
    pub live: crate::LiveSettings,
    /// `[catalogs]`: book catalogs and reading position sync.
    pub catalogs: crate::CatalogsSettings,
    /// Unknown top-level keys and tables, preserved.
    #[serde(flatten)]
    pub extra: toml::Table,
}

/// Keymap overrides as stored: action id to chord strings, for example
/// `next_sentence = ["Alt+.", "."]`. An empty list unbinds the action.
pub type KeymapOverrides = BTreeMap<String, Vec<String>>;

/// The result of loading `settings.toml`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SettingsLoad {
    /// The settings to use.
    pub settings: Settings,
    /// Set when the file could not be used at all: it was unreadable or not
    /// TOML, so defaults are in effect. The message says where the backup
    /// is. Show and announce it once.
    pub error: Option<String>,
    /// Individual values that were invalid or out of range and were replaced
    /// by defaults or clamped. The rest of the file was used.
    pub warnings: Vec<String>,
}

impl SettingsLoad {
    /// The error and warnings as one message for the user, if there is
    /// anything to say.
    pub fn message(&self) -> Option<String> {
        let mut parts: Vec<String> = self.error.iter().cloned().collect();
        if !self.warnings.is_empty() {
            parts.push(format!(
                "Some settings were invalid and use their defaults: {}",
                self.warnings.join("; ")
            ));
        }
        (!parts.is_empty()).then(|| parts.join(". "))
    }
}

/// `[speech.voice_params]` entry by entry: one bad entry is dropped and
/// reported, the rest kept.
fn voice_params_leniently(
    value: Option<toml::Value>,
    warnings: &mut Vec<String>,
) -> BTreeMap<String, RememberedVoice> {
    let mut out = BTreeMap::new();
    let Some(value) = value else {
        return out;
    };
    let toml::Value::Table(table) = value else {
        warnings.push("[speech.voice_params] is not a table".to_owned());
        return out;
    };
    for (key, v) in table {
        match v.try_into::<RememberedVoice>() {
            Ok(p) => {
                out.insert(key, p);
            }
            Err(_) => warnings.push(format!("speech.voice_params.{key} has an invalid value")),
        }
    }
    out
}

/// Deserializes one settings table leniently: the whole table when it is
/// valid, otherwise key by key, dropping (and reporting) the keys whose
/// values do not fit. Unknown keys always survive in the table's `extra`.
fn lenient_section<T>(name: &str, value: Option<toml::Value>, warnings: &mut Vec<String>) -> T
where
    T: serde::de::DeserializeOwned + Default,
{
    let Some(value) = value else {
        return T::default();
    };
    let toml::Value::Table(table) = value else {
        warnings.push(format!("[{name}] is not a table"));
        return T::default();
    };
    if let Ok(v) = toml::Value::Table(table.clone()).try_into::<T>() {
        return v;
    }
    let mut good = toml::Table::new();
    for (key, v) in table {
        let mut candidate = good.clone();
        candidate.insert(key.clone(), v);
        if toml::Value::Table(candidate.clone())
            .try_into::<T>()
            .is_ok()
        {
            good = candidate;
        } else {
            warnings.push(format!("{name}.{key} has an invalid value"));
        }
    }
    toml::Value::Table(good).try_into().unwrap_or_default()
}

impl Settings {
    /// Builds settings from a parsed TOML table, keeping every valid value,
    /// replacing invalid ones with defaults, and preserving unknown keys.
    /// Returns the warnings for the replaced values, then applies
    /// [`validate`](Self::validate).
    pub fn from_table(table: toml::Table) -> (Settings, Vec<String>) {
        let (mut s, mut w) = Settings::from_table_unclamped(table);
        w.extend(s.validate());
        (s, w)
    }

    /// [`from_table`](Self::from_table) without clamping out-of-range
    /// values, so an import can report them as errors instead.
    pub(crate) fn from_table_unclamped(mut table: toml::Table) -> (Settings, Vec<String>) {
        let mut w = Vec::new();
        for (old, new) in rename_legacy_settings(&mut table) {
            log::info!("settings: {old} is now {new}; its value is kept");
        }
        if migrate_keyer_memory(&mut table) {
            log::info!("settings: speech.cw.keyer_memory is now a choice; its meaning is kept");
        }
        if migrate_keying_follows(&mut table) {
            log::info!("settings: speech.cw.keying_follows is now part of keying_wpm");
        }
        for key in drop_removed_settings(&mut table) {
            log::info!("settings: {key} was removed and is dropped");
        }
        if migrate_preview_follow(&mut table) {
            log::info!("settings: preview.auto_reload and preview.live are now preview.follow");
        }
        // Engine sub-tables are read on their own, so one bad value in
        // `[speech.eci]` does not throw away the rest of `[speech]`.
        let mut speech_table = table.remove("speech");
        let mut sub = |name: &str| match &mut speech_table {
            Some(toml::Value::Table(t)) => t.remove(name),
            _ => None,
        };
        let (eci, sapi, apple) = (sub("eci"), sub("sapi"), sub("apple"));
        let (dectalk, piper, voice_params) = (sub("dectalk"), sub("piper"), sub("voice_params"));
        let (espeak, cw) = (sub("espeak"), sub("cw"));
        let mut speech: SpeechSettings = lenient_section("speech", speech_table, &mut w);
        speech.eci = lenient_section("speech.eci", eci, &mut w);
        speech.sapi = lenient_section("speech.sapi", sapi, &mut w);
        speech.apple = lenient_section("speech.apple", apple, &mut w);
        speech.dectalk = lenient_section("speech.dectalk", dectalk, &mut w);
        speech.espeak = lenient_section("speech.espeak", espeak, &mut w);
        speech.piper = lenient_section("speech.piper", piper, &mut w);
        speech.cw = lenient_section("speech.cw", cw, &mut w);
        speech.voice_params = voice_params_leniently(voice_params, &mut w);
        let mut normalization_table = table.remove("normalization");
        let (lexicon, medical) = match &mut normalization_table {
            Some(toml::Value::Table(t)) => {
                (t.remove("community_lexicon"), t.remove("medical_lexicon"))
            }
            _ => (None, None),
        };
        let mut normalization: NormalizationSettings =
            lenient_section("normalization", normalization_table, &mut w);
        normalization.community_lexicon =
            lenient_section("normalization.community_lexicon", lexicon, &mut w);
        normalization.medical_lexicon =
            lenient_section("normalization.medical_lexicon", medical, &mut w);
        // Each live source is read on its own, so one bad value drops
        // that value, not every source.
        let mut live_table = table.remove("live");
        let live_sources = match &mut live_table {
            Some(toml::Value::Table(t)) => t.remove("sources"),
            _ => None,
        };
        let mut live: crate::LiveSettings = lenient_section("live", live_table, &mut w);
        live.sources = crate::live_settings::live_sources_leniently(live_sources, &mut w);
        // Each catalog server is read on its own, as each live source is.
        let mut catalogs_table = table.remove("catalogs");
        let catalog_servers = match &mut catalogs_table {
            Some(toml::Value::Table(t)) => t.remove("servers"),
            _ => None,
        };
        let mut catalogs: crate::CatalogsSettings =
            lenient_section("catalogs", catalogs_table, &mut w);
        catalogs.servers =
            crate::catalog_settings::catalog_servers_leniently(catalog_servers, &mut w);
        let s = Settings {
            speech,
            highlight: lenient_section("highlight", table.remove("highlight"), &mut w),
            normalization,
            reading: lenient_section("reading", table.remove("reading"), &mut w),
            display: lenient_section("display", table.remove("display"), &mut w),
            editing: lenient_section("editing", table.remove("editing"), &mut w),
            authoring: lenient_section("authoring", table.remove("authoring"), &mut w),
            library: lenient_section("library", table.remove("library"), &mut w),
            keyboard: lenient_section("keyboard", table.remove("keyboard"), &mut w),
            accessibility: lenient_section("accessibility", table.remove("accessibility"), &mut w),
            export: lenient_section("export", table.remove("export"), &mut w),
            braille: lenient_section("braille", table.remove("braille"), &mut w),
            reading_aids: lenient_section("reading_aids", table.remove("reading_aids"), &mut w),
            preview: lenient_section("preview", table.remove("preview"), &mut w),
            lexicon: lenient_section("lexicon", table.remove("lexicon"), &mut w),
            stats: lenient_section("stats", table.remove("stats"), &mut w),
            summary: lenient_section("summary", table.remove("summary"), &mut w),
            dictation: lenient_section("dictation", table.remove("dictation"), &mut w),
            interface: lenient_section("interface", table.remove("interface"), &mut w),
            gui: lenient_section("gui", table.remove("gui"), &mut w),
            colors: lenient_section("colors", table.remove("colors"), &mut w),
            sync: lenient_section("sync", table.remove("sync"), &mut w),
            components: lenient_section("components", table.remove("components"), &mut w),
            updates: lenient_section("updates", table.remove("updates"), &mut w),
            live,
            catalogs,
            extra: table,
        };
        (s, w)
    }

    /// Clamps values to their supported ranges. Returns a message for each
    /// value changed. star validated nothing, so a bad value failed later
    /// (the star parity reference Part 3 §7 items 4 and 7).
    pub fn validate(&mut self) -> Vec<String> {
        self.fix_ranges()
            .into_iter()
            .map(|f| format!("{} {}; using {}", f.path, f.problem, f.using))
            .collect()
    }

    /// Clamps values to their supported ranges, describing each change.
    pub(crate) fn fix_ranges(&mut self) -> Vec<RangeFix> {
        let mut w = Vec::new();
        let mut fix = |path: String, problem: String, using: String| {
            w.push(RangeFix {
                path,
                problem,
                using,
            });
        };
        let rate = self.speech.rate.clamped();
        if rate != self.speech.rate {
            fix(
                "speech.rate".into(),
                format!(
                    "{} is outside {} to {} words per minute",
                    self.speech.rate.wpm(),
                    Rate::MIN_WPM,
                    Rate::MAX_WPM
                ),
                rate.wpm().to_string(),
            );
            self.speech.rate = rate;
        }
        let volume = Volume::new(self.speech.volume.percent());
        if volume != self.speech.volume {
            fix(
                "speech.volume".into(),
                format!(
                    "{} is outside 0 to 100 percent",
                    self.speech.volume.percent()
                ),
                volume.percent().to_string(),
            );
            self.speech.volume = volume;
        }
        let pitch = self.speech.pitch.clamped();
        if pitch != self.speech.pitch {
            fix(
                "speech.pitch".into(),
                format!(
                    "{} is outside {} to {} semitones",
                    self.speech.pitch.semitones(),
                    Pitch::MIN_SEMITONES,
                    Pitch::MAX_SEMITONES
                ),
                pitch.semitones().to_string(),
            );
            self.speech.pitch = pitch;
        }
        for (key, ms) in [
            ("pause_heading_ms", &mut self.speech.pause_heading_ms),
            ("pause_paragraph_ms", &mut self.speech.pause_paragraph_ms),
            ("pause_list_item_ms", &mut self.speech.pause_list_item_ms),
        ] {
            if *ms > MAX_PAUSE_MS {
                fix(
                    format!("speech.{key}"),
                    format!("{ms} is outside 0 to {MAX_PAUSE_MS} milliseconds"),
                    MAX_PAUSE_MS.to_string(),
                );
                *ms = MAX_PAUSE_MS;
            }
        }
        let cw = &mut self.speech.cw;
        for (key, wpm) in [
            ("wpm", &mut cw.wpm),
            ("effective_wpm", &mut cw.effective_wpm),
        ] {
            if !(CW_MIN_WPM..=CW_MAX_WPM).contains(wpm) {
                let c = (*wpm).clamp(CW_MIN_WPM, CW_MAX_WPM);
                fix(
                    format!("speech.cw.{key}"),
                    format!("{wpm} is outside {CW_MIN_WPM} to {CW_MAX_WPM} words per minute"),
                    c.to_string(),
                );
                *wpm = c;
            }
        }
        let (lo, hi) = CW_TONE_RANGE_HZ;
        for (key, hz) in [
            ("tone_hz", &mut cw.tone_hz),
            ("sidetone_hz", &mut cw.sidetone_hz),
        ] {
            if !(lo..=hi).contains(hz) {
                let c = (*hz).clamp(lo, hi);
                fix(
                    format!("speech.cw.{key}"),
                    format!("{hz} is outside {lo} to {hi} hertz"),
                    c.to_string(),
                );
                *hz = c;
            }
        }
        if cw.volume > 100 {
            fix(
                "speech.cw.volume".into(),
                format!("{} is outside 0 to 100 percent", cw.volume),
                "100".into(),
            );
            cw.volume = 100;
        }
        for (key, note) in [
            ("dit_note", &mut cw.dit_note),
            ("dah_note", &mut cw.dah_note),
            ("straight_note", &mut cw.straight_note),
        ] {
            if *note > 127 {
                fix(
                    format!("speech.cw.{key}"),
                    format!("{note} is outside the MIDI notes 0 to 127"),
                    "127".into(),
                );
                *note = 127;
            }
        }
        if cw.midi_channel > 16 {
            fix(
                "speech.cw.midi_channel".into(),
                format!(
                    "{} is outside the MIDI channels 1 to 16 (0 is any)",
                    cw.midi_channel
                ),
                "0".into(),
            );
            cw.midi_channel = 0;
        }
        // The chosen MIDI input, trimmed; automatic (empty) keeps no name.
        for text in [&mut cw.midi_input, &mut cw.midi_input_name] {
            let trimmed = text.trim();
            if trimmed.len() != text.len() {
                *text = trimmed.to_owned();
            }
        }
        // "Off" in any letter case is saved as "off".
        if is_midi_off(&cw.midi_input) && cw.midi_input != CW_MIDI_OFF {
            cw.midi_input = CW_MIDI_OFF.to_owned();
        }
        if cw.midi_input.is_empty() || cw.midi_input == CW_MIDI_OFF {
            cw.midi_input_name.clear();
        }
        // `same` needs no fixing; a number of its own is kept in range.
        if let CwOrSame::Own(wpm) = cw.keying_wpm
            && !(CW_MIN_WPM..=CW_MAX_KEYING_WPM).contains(&wpm)
        {
            let c = wpm.clamp(CW_MIN_WPM, CW_MAX_KEYING_WPM);
            fix(
                "speech.cw.keying_wpm".into(),
                format!("{wpm} is outside {CW_MIN_WPM} to {CW_MAX_KEYING_WPM} words per minute"),
                c.to_string(),
            );
            cw.keying_wpm = CwOrSame::Own(c);
        }
        if let CwOrSame::Own(level) = cw.sidetone_level
            && level > 100
        {
            fix(
                "speech.cw.sidetone_level".into(),
                format!("{level} is outside 0 to 100 percent"),
                "100".into(),
            );
            cw.sidetone_level = CwOrSame::Own(100);
        }
        for (key, value, (lo, hi), unit) in [
            (
                "keyer_weight",
                &mut cw.keyer_weight,
                CW_WEIGHT_RANGE,
                "percent",
            ),
            ("word_gap", &mut cw.word_gap, CW_WORD_GAP_RANGE, "units"),
            (
                "contact_filter_ms",
                &mut cw.contact_filter_ms,
                (0, CW_CONTACT_FILTER_MS),
                "milliseconds",
            ),
            (
                "sidetone_edge_ms",
                &mut cw.sidetone_edge_ms,
                (CW_SIDETONE_EDGE_MS.0, CW_SIDETONE_EDGE_MS.1),
                "milliseconds",
            ),
        ] {
            if !(lo..=hi).contains(value) {
                let c = (*value).clamp(lo, hi);
                fix(
                    format!("speech.cw.{key}"),
                    format!("{value} is outside {lo} to {hi} {unit}"),
                    c.to_string(),
                );
                *value = c;
            }
        }
        let (most, step) = CW_REPEAT_PAUSE_MS;
        let pause = (cw.repeat_pause_ms.min(most).saturating_add(step / 2) / step * step).min(most);
        if pause != cw.repeat_pause_ms {
            fix(
                "speech.cw.repeat_pause_ms".into(),
                format!(
                    "{} is not 0 to {most} milliseconds in steps of {step}",
                    cw.repeat_pause_ms
                ),
                pause.to_string(),
            );
            cw.repeat_pause_ms = pause;
        }
        let (lo, hi, step, _) = CW_TAP_LETTER_PAUSE_MS;
        let tap = (cw
            .tap_letter_pause_ms
            .clamp(lo, hi)
            .saturating_add(step / 2)
            / step
            * step)
            .clamp(lo, hi);
        if tap != cw.tap_letter_pause_ms {
            fix(
                "speech.cw.tap_letter_pause_ms".into(),
                format!(
                    "{} is not {lo} to {hi} milliseconds in steps of {step}",
                    cw.tap_letter_pause_ms
                ),
                tap.to_string(),
            );
            cw.tap_letter_pause_ms = tap;
        }
        for (key, value, (lo, hi, default), step, unit) in [
            ("keyer_dah", &mut cw.keyer_dah, CW_DAH_RANGE, 0.1, "dits"),
            (
                "letter_gap",
                &mut cw.letter_gap,
                CW_LETTER_GAP_RANGE,
                0.5,
                "units",
            ),
        ] {
            let fixed = cw_stepped(*value, (lo, hi, default), step);
            if fixed != *value {
                fix(
                    format!("speech.cw.{key}"),
                    format!("{value} is not {lo} to {hi} {unit} in steps of {step}"),
                    fixed.to_string(),
                );
                *value = fixed;
            }
        }
        // textweaver's own editing codes: kept in words; one that is not
        // dits and dahs goes back to its default.
        for (key, code, default) in [
            ("code_shift", &mut cw.code_shift, CW_CODE_SHIFT),
            ("code_backspace", &mut cw.code_backspace, CW_CODE_BACKSPACE),
            ("code_enter", &mut cw.code_enter, CW_CODE_ENTER),
            ("code_space", &mut cw.code_space, CW_CODE_SPACE),
            ("code_escape", &mut cw.code_escape, CW_CODE_ESCAPE),
            ("code_palette", &mut cw.code_palette, CW_CODE_PALETTE),
        ] {
            match cw_code_in_words(code) {
                Some(words) => {
                    if words != *code {
                        *code = words;
                    }
                }
                None => {
                    fix(
                        format!("speech.cw.{key}"),
                        format!("{code:?} is not dits and dahs"),
                        default.to_owned(),
                    );
                    *code = default.to_owned();
                }
            }
        }
        for (key, pairs, default) in [
            (
                "code_shift_figures",
                &mut cw.code_shift_figures,
                CW_SHIFT_FIGURES,
            ),
            ("code_shift_signs", &mut cw.code_shift_signs, CW_SHIFT_SIGNS),
        ] {
            if !cw_shift_pairs_shaped(pairs) {
                fix(
                    format!("speech.cw.{key}"),
                    format!("{pairs:?} is not up to {CW_SHIFT_PAIRS_MAX} pairs of two characters"),
                    default.to_owned(),
                );
                *pairs = default.to_owned();
            }
        }
        let (lo, hi) = CW_PRACTICE_SEND_PAUSE_MS;
        if !(lo..=hi).contains(&cw.practice_send_pause_ms) {
            let c = cw.practice_send_pause_ms.clamp(lo, hi);
            fix(
                "speech.cw.practice_send_pause_ms".into(),
                format!(
                    "{} is outside {lo} to {hi} milliseconds",
                    cw.practice_send_pause_ms
                ),
                c.to_string(),
            );
            cw.practice_send_pause_ms = c;
        }
        for (key, value, (lo, hi), unit) in [
            (
                "practice_threshold",
                &mut cw.practice_threshold,
                CW_PRACTICE_THRESHOLD,
                "percent",
            ),
            (
                "practice_group",
                &mut cw.practice_group,
                CW_PRACTICE_GROUP,
                "characters",
            ),
            (
                "practice_groups",
                &mut cw.practice_groups,
                CW_PRACTICE_GROUPS,
                "groups",
            ),
        ] {
            if !(lo..=hi).contains(value) {
                let c = (*value).clamp(lo, hi);
                fix(
                    format!("speech.cw.{key}"),
                    format!("{value} is outside {lo} to {hi} {unit}"),
                    c.to_string(),
                );
                *value = c;
            }
        }
        if cw.practice_delay_ms > CW_PRACTICE_DELAY_MS {
            fix(
                "speech.cw.practice_delay_ms".into(),
                format!(
                    "{} is outside 0 to {CW_PRACTICE_DELAY_MS} milliseconds",
                    cw.practice_delay_ms
                ),
                CW_PRACTICE_DELAY_MS.to_string(),
            );
            cw.practice_delay_ms = CW_PRACTICE_DELAY_MS;
        }
        let (lo, hi) = CW_PRACTICE_LISTEN_PAUSE_MS;
        if !(lo..=hi).contains(&cw.practice_listen_pause_ms) {
            let c = cw.practice_listen_pause_ms.clamp(lo, hi);
            fix(
                "speech.cw.practice_listen_pause_ms".into(),
                format!(
                    "{} is outside {lo} to {hi} milliseconds",
                    cw.practice_listen_pause_ms
                ),
                c.to_string(),
            );
            cw.practice_listen_pause_ms = c;
        }
        if cw.practice_session_minutes > CW_PRACTICE_SESSION_MINUTES {
            fix(
                "speech.cw.practice_session_minutes".into(),
                format!(
                    "{} is outside 0 to {CW_PRACTICE_SESSION_MINUTES} minutes",
                    cw.practice_session_minutes
                ),
                CW_PRACTICE_SESSION_MINUTES.to_string(),
            );
            cw.practice_session_minutes = CW_PRACTICE_SESSION_MINUTES;
        }
        let zoom = cw_tree_zoom_step(cw.tree_zoom);
        if zoom != cw.tree_zoom {
            let (lo, hi, _) = CW_TREE_ZOOM;
            fix(
                "speech.cw.tree_zoom".into(),
                format!(
                    "{} is not {lo} to {hi} percent in steps of {CW_TREE_ZOOM_STEP}",
                    cw.tree_zoom
                ),
                zoom.to_string(),
            );
            cw.tree_zoom = zoom;
        }
        let (lo, hi) = PREVIEW_DELAY_RANGE_MS;
        let delay = self.preview.pane_delay_ms;
        if !(lo..=hi).contains(&delay) {
            let c = delay.clamp(lo, hi);
            fix(
                "preview.pane_delay_ms".into(),
                format!("{delay} is outside {lo} to {hi} milliseconds"),
                c.to_string(),
            );
            self.preview.pane_delay_ms = c;
        }
        for (name, wpm) in &mut self.speech.speed_presets {
            let c = (*wpm).clamp(Rate::MIN_WPM, Rate::MAX_WPM);
            if c != *wpm {
                fix(
                    format!("speech.speed_presets.{name}"),
                    format!(
                        "{wpm} is outside {} to {} words per minute",
                        Rate::MIN_WPM,
                        Rate::MAX_WPM
                    ),
                    c.to_string(),
                );
                *wpm = c;
            }
        }
        let lead = self.highlight.lead_words.clamp(-5, 5);
        if lead != self.highlight.lead_words {
            fix(
                "highlight.lead_words".into(),
                format!("{} is outside -5 to 5", self.highlight.lead_words),
                lead.to_string(),
            );
            self.highlight.lead_words = lead;
        }
        let speed = self.highlight.speed;
        let fixed = if speed.is_finite() {
            speed.clamp(0.5, 1.5)
        } else {
            1.0
        };
        if !speed.is_finite() || (fixed - speed).abs() > f32::EPSILON {
            fix(
                "highlight.speed".into(),
                format!("{speed} is outside 0.5 to 1.5"),
                fixed.to_string(),
            );
            self.highlight.speed = fixed;
        }
        if self.highlight.palette.len() > PALETTE_MAX {
            fix(
                "highlight.palette".into(),
                format!(
                    "has {} entries, more than {PALETTE_MAX}",
                    self.highlight.palette.len()
                ),
                format!("the first {PALETTE_MAX}"),
            );
            self.highlight.palette.truncate(PALETTE_MAX);
        }
        if self.highlight.palette.is_empty() {
            fix(
                "highlight.palette".into(),
                "is empty".into(),
                "the starting palette".into(),
            );
            self.highlight.palette = default_palette();
        }
        for (i, e) in self.highlight.palette.iter_mut().enumerate() {
            if e.name.trim().is_empty() {
                let name = e.color.trim().to_owned();
                fix(
                    format!("highlight.palette entry {}", i + 1),
                    "has no name".into(),
                    format!("\"{name}\""),
                );
                e.name = name;
            }
        }
        let mut at_least = |value: &mut usize, min: usize, name: &str| {
            if *value < min {
                fix(
                    name.to_owned(),
                    format!("{value} is below {min}"),
                    min.to_string(),
                );
                *value = min;
            }
        };
        at_least(
            &mut self.reading.nav_history_size,
            1,
            "reading.nav_history_size",
        );
        at_least(&mut self.library.recent_limit, 1, "library.recent_limit");
        at_least(&mut self.editing.undo_steps, 1, "editing.undo_steps");
        at_least(
            &mut self.editing.undo_memory_mb,
            1,
            "editing.undo_memory_mb",
        );
        if self.display.tab_width == 0 {
            fix(
                "display.tab_width".into(),
                "0 is below 1".into(),
                "4".into(),
            );
            self.display.tab_width = 4;
        }
        if let Some(problem) = self.reading_aids.font.range_problem() {
            let fixed = self.reading_aids.font.clamped();
            fix(
                "reading_aids.font".into(),
                problem,
                format!(
                    "{}, {} points, weight {}",
                    fixed.family, fixed.size_pt, fixed.weight
                ),
            );
            self.reading_aids.font = fixed;
        }
        if self.editing.autosave_interval_secs < 5 {
            fix(
                "editing.autosave_interval_secs".into(),
                format!("{} is below 5", self.editing.autosave_interval_secs),
                "5".into(),
            );
            self.editing.autosave_interval_secs = 5;
        }
        let cells = self.braille.display_cells;
        let (low, high) = DISPLAY_CELLS_RANGE;
        if !(low..=high).contains(&cells) {
            let fixed = cells.clamp(low, high);
            fix(
                "braille.display_cells".into(),
                format!("{cells} is outside {low} to {high}"),
                fixed.to_string(),
            );
            self.braille.display_cells = fixed;
        }
        let sentences = self.summary.sentences;
        let max = SummarySettings::MAX_SENTENCES;
        if !(1..=max).contains(&sentences) {
            let fixed = sentences.clamp(1, max);
            fix(
                "summary.sentences".into(),
                format!("{sentences} is outside 1 to {max}"),
                fixed.to_string(),
            );
            self.summary.sentences = fixed;
        }
        let max = crate::live_settings::LIVE_SECONDS_MAX;
        for (key, seconds) in [
            ("min_interval_seconds", &mut self.live.min_interval_seconds),
            ("quiet_hint_seconds", &mut self.live.quiet_hint_seconds),
        ] {
            if *seconds > max {
                fix(
                    format!("live.{key}"),
                    format!("{seconds} is outside 0 to {max} seconds"),
                    max.to_string(),
                );
                *seconds = max;
            }
        }
        for (path, problem, using) in self.catalogs.fix_ranges() {
            fix(path, problem, using);
        }
        w
    }

    /// The settings as TOML, keeping only values that differ from the
    /// defaults, plus every unknown key. A default that changes in a later
    /// release therefore reaches users who never changed it (star wrote every
    /// default and needed migrations to fix old ones, Part 3 §7 item 2).
    pub fn to_minimal_toml(&self) -> Result<String, toml::ser::Error> {
        let full = toml::Table::try_from(self)?;
        let defaults = toml::Table::try_from(Settings::default())?;
        let out = minimal_table(full, &defaults, "");
        let body = toml::to_string_pretty(&out)?;
        Ok(format!("{SETTINGS_HEADER}{body}"))
    }
}

/// Writes into `target` every setting that differs between `before` and
/// `after`, table by table, so settings neither side touched keep the
/// target's values. A setting `after` no longer has is removed.
fn merge_changes(target: &mut toml::Table, before: &toml::Table, after: &toml::Table) {
    let keys: std::collections::BTreeSet<&String> = before.keys().chain(after.keys()).collect();
    for key in keys {
        match (before.get(key), after.get(key)) {
            (Some(b), Some(a)) if b == a => {}
            (Some(toml::Value::Table(b)), Some(toml::Value::Table(a))) => {
                match target.get_mut(key) {
                    Some(toml::Value::Table(t)) => merge_changes(t, b, a),
                    _ => {
                        target.insert(key.clone(), toml::Value::Table(a.clone()));
                    }
                }
            }
            (_, Some(a)) => {
                target.insert(key.clone(), a.clone());
            }
            (Some(_), None) => {
                target.remove(key);
            }
            (None, None) => {}
        }
    }
}

/// A value outside its supported range, clamped by
/// [`Settings::fix_ranges`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RangeFix {
    /// Dotted path, such as `speech.rate`.
    pub(crate) path: String,
    /// What is wrong, such as `5000 is outside 50 to 900 words per minute`.
    pub(crate) problem: String,
    /// The value used instead.
    pub(crate) using: String,
}

/// Tables whose own keys are compared one by one with the defaults. Every
/// other table-valued setting (`speed_presets`, `pronunciations`, ...) is a
/// map that replaces its default as a whole, so it is stored whole.
pub(crate) const STRUCT_TABLES: [&str; 41] = [
    "keyboard",
    "colors",
    "sync",
    "components",
    "updates",
    "preview",
    "lexicon",
    "stats",
    "summary",
    "dictation",
    "interface",
    "gui",
    "accessibility",
    "reading_aids",
    "reading_aids.rsvp",
    "reading_aids.bionic_options",
    "reading_aids.spacing",
    "reading_aids.font",
    "reading_aids.ruler",
    "reading_aids.syllable_options",
    "export",
    "braille",
    "normalization.community_lexicon",
    "normalization.medical_lexicon",
    "speech",
    "speech.eci",
    "speech.sapi",
    "speech.apple",
    "speech.dectalk",
    "speech.espeak",
    "speech.piper",
    "speech.cw",
    "highlight",
    "normalization",
    "reading",
    "display",
    "editing",
    "authoring",
    "library",
    "live",
    "catalogs",
];

/// `table` without the values equal to `defaults`, descending into the
/// [`STRUCT_TABLES`]; empty sub-tables are dropped.
fn minimal_table(table: toml::Table, defaults: &toml::Table, path: &str) -> toml::Table {
    let mut out = toml::Table::new();
    for (key, value) in table {
        let sub_path = if path.is_empty() {
            key.clone()
        } else {
            format!("{path}.{key}")
        };
        match (value, defaults.get(&key)) {
            (toml::Value::Table(t), Some(toml::Value::Table(d)))
                if STRUCT_TABLES.contains(&sub_path.as_str()) =>
            {
                let kept = minimal_table(t, d, &sub_path);
                if !kept.is_empty() {
                    out.insert(key, toml::Value::Table(kept));
                }
            }
            (value, Some(d)) if *d == value => {}
            (value, _) => {
                out.insert(key, value);
            }
        }
    }
    out
}

const SETTINGS_HEADER: &str = "\
# textweaver settings. Only values that differ from the defaults are stored;
# remove a line to return to the default. Unknown keys are kept.

";

/// Loads and saves `settings.toml` and `keymap.toml`.
///
/// Nothing is written unless the caller saves: textweaver writes settings
/// only on an explicit change (star rewrote the whole file on every `set`,
/// Part 3 §7 item 1).
#[derive(Clone, Debug)]
pub struct SettingsStore {
    paths: Paths,
}

impl SettingsStore {
    /// A store over `paths`.
    pub fn new(paths: Paths) -> Self {
        SettingsStore { paths }
    }

    /// The paths in use.
    pub fn paths(&self) -> &Paths {
        &self.paths
    }

    /// Loads settings. A missing file gives defaults. A corrupt file is
    /// copied aside and defaults are returned with a message for the user
    /// (star's behavior, kept). Invalid individual values are replaced by
    /// their defaults and reported in the message too. Never panics.
    pub fn load(&self) -> (Settings, Option<String>) {
        let loaded = self.load_detailed();
        let message = loaded.message();
        (loaded.settings, message)
    }

    /// Loads settings, reporting the file-level error and per-value warnings
    /// separately.
    pub fn load_detailed(&self) -> SettingsLoad {
        let path = self.paths.settings_file();
        let bytes = match std::fs::read(&path) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return SettingsLoad::default(),
            Err(e) => {
                return SettingsLoad {
                    error: Some(format!(
                        "Settings file could not be read ({e}); using defaults for this session"
                    )),
                    ..SettingsLoad::default()
                };
            }
        };
        let parsed = std::str::from_utf8(&bytes)
            .map_err(|e| e.to_string())
            .and_then(|t| t.parse::<toml::Table>().map_err(|e| e.message().to_owned()));
        match parsed {
            Ok(table) => {
                let (settings, warnings) = Settings::from_table(table);
                SettingsLoad {
                    settings,
                    error: None,
                    warnings,
                }
            }
            Err(reason) => {
                let backup = backup_path(&path);
                let saved = std::fs::copy(&path, &backup).is_ok();
                let mut msg = format!(
                    "Settings file was unreadable and has been reset to defaults ({})",
                    reason.trim()
                );
                if saved {
                    msg.push_str(&format!("; backup saved to {}", backup.display()));
                }
                SettingsLoad {
                    settings: Settings::default(),
                    error: Some(msg),
                    warnings: Vec::new(),
                }
            }
        }
    }

    /// Saves settings atomically, storing only non-default values. Call only
    /// on an explicit change. A file that already holds exactly this text
    /// is left alone (W9a-d): no write, no change of its modification time
    /// for a sync service or a second window to react to.
    pub fn save(&self, settings: &Settings) -> Result<(), StoreError> {
        let path = self.paths.settings_file();
        let text = settings.to_minimal_toml().map_err(|e| StoreError::Parse {
            path: path.clone(),
            message: e.to_string(),
        })?;
        if std::fs::read(&path).is_ok_and(|old| old == text.as_bytes()) {
            return Ok(());
        }
        atomic_write(&path, text.as_bytes())
    }

    /// Saves `settings` only when they differ from `previous` (the settings
    /// as last loaded or saved). Returns whether a write happened.
    pub fn save_if_changed(
        &self,
        settings: &Settings,
        previous: &Settings,
    ) -> Result<bool, StoreError> {
        if settings == previous {
            return Ok(false);
        }
        self.save(settings).map(|()| true)
    }

    /// Saves `settings` without undoing changes another program made to
    /// the file since `base` (the settings as this process last loaded or saved them):
    /// only the settings that differ between `base` and `settings` are
    /// written over the file's current values, one setting at a time, and
    /// every other setting keeps what the file holds now (a folder added
    /// by `tw library add`, a second window's change). A missing or
    /// unreadable file is written whole, as [`save`](Self::save) does.
    /// Returns whether the file kept values that differ from `settings`.
    pub fn save_merged(&self, settings: &Settings, base: &Settings) -> Result<bool, StoreError> {
        let path = self.paths.settings_file();
        let on_disk = std::fs::read_to_string(&path)
            .ok()
            .and_then(|t| t.parse::<toml::Table>().ok());
        let Some(disk_table) = on_disk else {
            self.save(settings)?;
            return Ok(false);
        };
        let parse_err = |e: toml::ser::Error| StoreError::Parse {
            path: path.clone(),
            message: e.to_string(),
        };
        let (disk, _) = Settings::from_table(disk_table);
        let mine = toml::Table::try_from(settings).map_err(parse_err)?;
        let before = toml::Table::try_from(base).map_err(parse_err)?;
        let mut merged = toml::Table::try_from(&disk).map_err(parse_err)?;
        merge_changes(&mut merged, &before, &mine);
        let kept = merged != mine;
        let (merged, _) = Settings::from_table(merged);
        self.save(&merged)?;
        Ok(kept)
    }

    /// Loads keymap overrides (empty when the file is missing).
    pub fn load_keymap(&self) -> Result<KeymapOverrides, StoreError> {
        let path = self.paths.keymap_file();
        match std::fs::read_to_string(&path) {
            Ok(text) => toml::from_str(&text).map_err(|e| StoreError::Parse {
                path,
                message: e.message().to_owned(),
            }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(KeymapOverrides::new()),
            Err(source) => Err(StoreError::Io { path, source }),
        }
    }

    /// Saves keymap overrides atomically.
    pub fn save_keymap(&self, overrides: &KeymapOverrides) -> Result<(), StoreError> {
        let path = self.paths.keymap_file();
        let text = toml::to_string_pretty(overrides).map_err(|e| StoreError::Parse {
            path: path.clone(),
            message: e.to_string(),
        })?;
        atomic_write(&path, text.as_bytes())
    }
}

/// `settings.toml.corrupt-YYYYmmdd-HHMMSS.bak` (UTC), with a counter when
/// that name is taken.
fn backup_path(path: &std::path::Path) -> PathBuf {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "settings.toml".to_owned());
    let stamp = crate::time::file_stamp(crate::now_ts());
    let mut candidate = path.with_file_name(format!("{name}.corrupt-{stamp}.bak"));
    let mut n = 2;
    while candidate.exists() {
        candidate = path.with_file_name(format!("{name}.corrupt-{stamp}-{n}.bak"));
        n += 1;
    }
    candidate
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> (tempfile::TempDir, SettingsStore) {
        let dir = tempfile::tempdir().unwrap();
        let store = SettingsStore::new(Paths::under(dir.path()));
        std::fs::create_dir_all(&store.paths().config_dir).unwrap();
        (dir, store)
    }

    fn write(store: &SettingsStore, text: &str) {
        std::fs::write(store.paths().settings_file(), text).unwrap();
    }

    fn config_files(store: &SettingsStore) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(&store.paths().config_dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        v.sort();
        v
    }

    #[test]
    fn round_trip_preserves_unknown_keys() {
        let (_d, store) = store();
        write(
            &store,
            "future_key = 1\n[speech]\nrate = 300\nnew_engine_option = \"x\"\n[future_table]\na = 1\n",
        );
        let (s, err) = store.load();
        assert!(err.is_none());
        assert_eq!(s.speech.rate, Rate::Wpm(300));
        assert_eq!(s.speech.volume, Volume::default());
        store.save(&s).unwrap();
        let text = std::fs::read_to_string(store.paths().settings_file()).unwrap();
        assert!(text.contains("future_key"));
        assert!(text.contains("new_engine_option"));
        assert!(text.contains("[future_table]"));
        assert_eq!(store.load().0, s);
    }

    /// Wave 2 additions for the app (Agent D3): the community lexicon and
    /// audio export options, with star's defaults, read leniently, and
    /// stored only when changed.
    #[test]
    fn lexicon_and_export_settings_default_round_trip_and_stay_minimal() {
        let s = Settings::default();
        assert!(!s.normalization.community_lexicon.enabled);
        assert_eq!(s.normalization.community_lexicon.dir, None);
        assert_eq!(s.normalization.community_lexicon.language, "ENU");
        assert!(!s.normalization.medical_lexicon.enabled);
        assert_eq!(s.normalization.medical_lexicon.overlay, None);
        assert_eq!(s.export.subtitle_format, SubtitleFormat::Srt);
        assert!(!s.export.subtitle_word_level);
        assert!(!s.export.subtitles_with_audio);
        let text = s.to_minimal_toml().unwrap();
        assert!(
            !text.contains("community_lexicon")
                && !text.contains("medical_lexicon")
                && !text.contains("[export]")
        );

        let (_d, store) = store();
        write(
            &store,
            "[normalization]\nnumbers = false\n[normalization.community_lexicon]\nenabled = true\nlanguage = \"DEU\"\nfuture = 1\n[normalization.medical_lexicon]\nenabled = true\noverlay = \"my-terms.toml\"\n[export]\nsubtitle_format = \"vtt\"\nsubtitle_word_level = true\nsubtitles_with_audio = true\n",
        );
        let (s, err) = store.load();
        assert!(err.is_none(), "{err:?}");
        assert!(!s.normalization.numbers);
        let lex = &s.normalization.community_lexicon;
        assert!(lex.enabled);
        assert_eq!(lex.language, "DEU");
        assert_eq!(lex.extra["future"].as_integer(), Some(1));
        let medical = &s.normalization.medical_lexicon;
        assert!(medical.enabled);
        assert_eq!(medical.overlay, Some(PathBuf::from("my-terms.toml")));
        assert_eq!(s.export.subtitle_format, SubtitleFormat::Vtt);
        assert_eq!(s.export.subtitle_format.extension(), "vtt");
        assert!(s.export.subtitle_word_level && s.export.subtitles_with_audio);
        store.save(&s).unwrap();
        assert_eq!(store.load().0, s);
        let text = std::fs::read_to_string(store.paths().settings_file()).unwrap();
        assert!(
            !text.contains("dir"),
            "unchanged values are not written: {text}"
        );

        // A bad value costs only itself.
        write(
            &store,
            "[normalization.community_lexicon]\nenabled = \"yes\"\nlanguage = \"DEU\"\n[export]\nsubtitle_format = \"sub\"\nsubtitle_word_level = true\n",
        );
        let (s, _) = store.load();
        assert!(!s.normalization.community_lexicon.enabled);
        assert_eq!(s.normalization.community_lexicon.language, "DEU");
        assert_eq!(s.export.subtitle_format, SubtitleFormat::Srt);
        assert!(s.export.subtitle_word_level);
    }

    /// Spoken math settings (Agent V): normal verbosity and no ASCIIMath by
    /// default, stored only when changed, and a bad value costs only itself.
    #[test]
    fn math_settings_default_round_trip_and_stay_minimal() {
        let s = Settings::default();
        assert!(s.normalization.math);
        assert_eq!(s.normalization.math_verbosity, Verbosity::Normal);
        assert_eq!(s.normalization.asciimath_delimiter, None);
        let text = s.to_minimal_toml().unwrap();
        assert!(!text.contains("math_verbosity") && !text.contains("asciimath"));

        let (_d, store) = store();
        write(
            &store,
            "[normalization]\nmath_verbosity = \"high\"\nasciimath_delimiter = \"`\"\n",
        );
        let (s, err) = store.load();
        assert!(err.is_none(), "{err:?}");
        assert_eq!(s.normalization.math_verbosity, Verbosity::High);
        assert_eq!(s.normalization.asciimath_delimiter, Some('`'));
        store.save(&s).unwrap();
        assert_eq!(store.load().0, s);
        let text = std::fs::read_to_string(store.paths().settings_file()).unwrap();
        assert!(text.contains("math_verbosity = \"high\""), "{text}");
        assert!(text.contains("asciimath_delimiter = \"`\""), "{text}");
        assert!(
            !text.contains("numbers"),
            "unchanged values stay out: {text}"
        );

        // Invalid values fall back to the defaults, one by one.
        write(
            &store,
            "[normalization]\nmath_verbosity = \"loud\"\nasciimath_delimiter = \"``\"\nnumbers = false\n",
        );
        let (s, err) = store.load();
        assert_eq!(s.normalization.math_verbosity, Verbosity::Normal);
        assert_eq!(s.normalization.asciimath_delimiter, None);
        assert!(!s.normalization.numbers);
        let err = err.unwrap_or_default();
        assert!(err.contains("normalization.math_verbosity"), "{err}");
        assert!(err.contains("normalization.asciimath_delimiter"), "{err}");
    }

    /// The math engine (W4c1): textweaver's own by default, stored only
    /// when changed, and a bad value costs only itself.
    #[test]
    fn math_engine_default_round_trip_and_bad_value() {
        let s = Settings::default();
        assert_eq!(s.reading.math_engine, MathEngine::Builtin);
        assert!(!s.to_minimal_toml().unwrap().contains("math_engine"));

        let (_d, store) = store();
        for (value, engine) in [
            ("mathcat", MathEngine::MathCat),
            ("mathcat_simplespeak", MathEngine::MathCatSimpleSpeak),
            ("builtin", MathEngine::Builtin),
        ] {
            write(&store, &format!("[reading]\nmath_engine = \"{value}\"\n"));
            let (s, err) = store.load();
            assert!(err.is_none(), "{err:?}");
            assert_eq!(s.reading.math_engine, engine);
        }
        write(
            &store,
            "[reading]\nmath_engine = \"mathcat\"\nwrap_navigation = true\n",
        );
        let (s, _) = store.load();
        store.save(&s).unwrap();
        assert_eq!(store.load().0, s);
        let text = std::fs::read_to_string(store.paths().settings_file()).unwrap();
        assert!(text.contains("math_engine = \"mathcat\""), "{text}");

        write(
            &store,
            "[reading]\nmath_engine = \"eloquent\"\nwrap_navigation = true\n",
        );
        let (s, err) = store.load();
        assert_eq!(s.reading.math_engine, MathEngine::Builtin);
        assert!(s.reading.wrap_navigation);
        assert!(err.unwrap_or_default().contains("reading.math_engine"));
    }

    /// Unicode math in the reading view (W4g): the source by default,
    /// stored only when changed, and a bad value costs only itself.
    #[test]
    fn math_display_default_round_trip_and_bad_value() {
        let s = Settings::default();
        assert_eq!(s.reading.math_display, MathDisplay::Source);
        assert!(!s.to_minimal_toml().unwrap().contains("math_display"));
        let (_d, store) = store();
        write(
            &store,
            "[reading]
math_display = \"unicode\"
",
        );
        let (s, err) = store.load();
        assert!(err.is_none(), "{err:?}");
        assert_eq!(s.reading.math_display, MathDisplay::Unicode);
        store.save(&s).unwrap();
        let text = std::fs::read_to_string(store.paths().settings_file()).unwrap();
        assert!(text.contains("math_display = \"unicode\""), "{text}");
        write(
            &store,
            "[reading]
math_display = \"pretty\"
wrap_navigation = true
",
        );
        let (s, err) = store.load();
        assert_eq!(s.reading.math_display, MathDisplay::Source);
        assert!(s.reading.wrap_navigation);
        assert!(err.unwrap_or_default().contains("reading.math_display"));
    }

    /// The Braille view's settings (beta 4): off, uncontracted, 40 cells by
    /// default, stored only when changed, and the cells kept in range.
    #[test]
    fn braille_view_settings_default_round_trip_and_range() {
        let s = Settings::default();
        assert_eq!(s.braille.grade, BrailleGrade::Uncontracted);
        assert_eq!(s.braille.display_cells, 40);
        assert!(!s.braille.viewer && !s.braille.viewer_print_line);
        assert!(!s.braille.viewer_cell_outlines);
        assert!(!s.to_minimal_toml().unwrap().contains("[braille]"));
        let (_d, store) = store();
        write(
            &store,
            "[braille]\ngrade = \"contracted\"\ndisplay_cells = 20\nviewer = true\n",
        );
        let (s, err) = store.load();
        assert!(err.is_none(), "{err:?}");
        assert_eq!(s.braille.grade, BrailleGrade::Contracted);
        assert_eq!(s.braille.display_cells, 20);
        assert!(s.braille.viewer);
        write(&store, "[braille]\ndisplay_cells = 400\n");
        let (s, err) = store.load();
        assert_eq!(s.braille.display_cells, 120);
        assert!(err.unwrap_or_default().contains("braille.display_cells"));
    }

    /// The math braille code (W5c4): Nemeth by default, stored only when
    /// changed, and a bad value costs only itself.
    #[test]
    fn braille_math_code_default_round_trip_and_bad_value() {
        let s = Settings::default();
        assert_eq!(s.braille.math_code, MathBrailleCode::Nemeth);
        assert!(!s.to_minimal_toml().unwrap().contains("[braille]"));
        let (_d, store) = store();
        write(&store, "[braille]\nmath_code = \"ueb\"\n");
        let (s, err) = store.load();
        assert!(err.is_none(), "{err:?}");
        assert_eq!(s.braille.math_code, MathBrailleCode::Ueb);
        store.save(&s).unwrap();
        let text = std::fs::read_to_string(store.paths().settings_file()).unwrap();
        assert!(text.contains("[braille]\nmath_code = \"ueb\""), "{text}");
        write(&store, "[braille]\nmath_code = \"moon\"\nfuture = 1\n");
        let (s, err) = store.load();
        assert_eq!(s.braille.math_code, MathBrailleCode::Nemeth);
        assert!(s.braille.extra.contains_key("future"));
        assert!(err.unwrap_or_default().contains("braille.math_code"));
    }

    /// The BRF table format (W6b): linear by default, stored only when
    /// changed, and a bad value costs only itself.
    #[test]
    fn braille_table_format_default_round_trip_and_bad_value() {
        let s = Settings::default();
        assert_eq!(s.braille.table_format, BrailleTableFormat::Linear);
        assert!(!s.to_minimal_toml().unwrap().contains("[braille]"));
        let (_d, store) = store();
        write(&store, "[braille]\ntable_format = \"stairstep\"\n");
        let (s, err) = store.load();
        assert!(err.is_none(), "{err:?}");
        assert_eq!(s.braille.table_format, BrailleTableFormat::Stairstep);
        store.save(&s).unwrap();
        let text = std::fs::read_to_string(store.paths().settings_file()).unwrap();
        assert!(text.contains("table_format = \"stairstep\""), "{text}");
        write(&store, "[braille]\ntable_format = \"spiral\"\n");
        let (s, err) = store.load();
        assert_eq!(s.braille.table_format, BrailleTableFormat::Linear);
        assert!(err.unwrap_or_default().contains("braille.table_format"));
    }

    /// The code BRF files are read in: UEB by default, stored only when
    /// changed, and a bad value costs only itself.
    #[test]
    fn braille_brf_code_default_round_trip_and_bad_value() {
        let s = Settings::default();
        assert_eq!(s.braille.brf_code, BrfCode::Ueb);
        assert!(!s.to_minimal_toml().unwrap().contains("[braille]"));
        let (_d, store) = store();
        write(&store, "[braille]\nbrf_code = \"ebae\"\n");
        let (s, err) = store.load();
        assert!(err.is_none(), "{err:?}");
        assert_eq!(s.braille.brf_code, BrfCode::Ebae);
        store.save(&s).unwrap();
        let text = std::fs::read_to_string(store.paths().settings_file()).unwrap();
        assert!(text.contains("brf_code = \"ebae\""), "{text}");
        write(&store, "[braille]\nbrf_code = \"moon\"\n");
        let (s, err) = store.load();
        assert_eq!(s.braille.brf_code, BrfCode::Ueb);
        assert!(err.unwrap_or_default().contains("braille.brf_code"));
    }

    #[test]
    fn theme_following_defaults_and_round_trip() {
        let s = Settings::default();
        assert_eq!(s.display.theme, "galaxy");
        assert!(s.display.follow_os_theme);
        assert!(!s.display.theme_explicit);
        let (_d, store) = store();
        let mut s = Settings::default();
        s.display.theme = "nord".into();
        s.display.theme_explicit = true;
        s.display.follow_os_theme = false;
        store.save(&s).unwrap();
        assert_eq!(store.load().0, s);
        assert_eq!(
            store.paths().themes_dir(),
            store.paths().config_dir.join("themes")
        );
    }

    #[test]
    fn reading_aids_default_round_trip_and_stay_minimal() {
        let s = Settings::default();
        assert!(!s.reading_aids.bionic && !s.reading_aids.syllables);
        assert_eq!(s.reading_aids.rsvp.wpm, 300);
        assert_eq!(
            s.reading_aids.ruler.mode,
            crate::reading_aids::RulerMode::Off
        );
        let text = s.to_minimal_toml().unwrap();
        assert!(!text.contains("reading_aids"), "{text}");
        let (_d, store) = store();
        write(
            &store,
            "[reading_aids]\nbionic = true\n[reading_aids.rsvp]\nwpm = 450\nposition = \"center\"\n[reading_aids.ruler]\nmode = \"ruler\"\n[reading_aids.spacing]\nline_height = 2.0\n",
        );
        let (s, err) = store.load();
        assert!(err.is_none(), "{err:?}");
        let a = &s.reading_aids;
        assert!(a.bionic);
        assert_eq!(a.rsvp.wpm, 450);
        assert_eq!(a.rsvp.position, crate::reading_aids::RsvpPosition::Center);
        assert_eq!(a.ruler.mode, crate::reading_aids::RulerMode::Ruler);
        assert!((a.spacing.line_height - 2.0).abs() < 1e-6);
        store.save(&s).unwrap();
        assert_eq!(store.load().0, s);
        let text = std::fs::read_to_string(store.paths().settings_file()).unwrap();
        assert!(
            text.contains("wpm = 450") && !text.contains("clause_pause"),
            "{text}"
        );
    }

    #[test]
    fn corrupt_file_resets_with_message() {
        let (_d, store) = store();
        write(&store, "{ not toml");
        let (s, err) = store.load();
        assert_eq!(s, Settings::default());
        assert!(err.unwrap().contains("reset"));
    }

    #[test]
    fn defaults_match_star() {
        let s = Settings::default();
        assert_eq!(s.speech.rate.wpm(), 265);
        assert_eq!(s.reading.nav_history_size, 50);
        assert_eq!(s.display.tab_width, 4);
        assert_eq!(s.speech.speed_presets["skim"], 350);
        assert_eq!(s.speech.speed_presets["normal"], 265);
        assert_eq!(s.speech.speed_presets["study"], 200);
        assert_eq!(s.speech.speed_presets["slow"], 150);
        assert_eq!(s.display.theme, "galaxy");
        assert!(s.reading.auto_resume);
        assert!(!s.speech.skip_code);
        assert_eq!(s.library.recent_limit, 20);
        assert_eq!(s.editing.autosave_interval_secs, 20);
    }

    /// star's `tts_prefer_voice` default is `"eloquence"` (ETI-Eloquence).
    #[test]
    fn prefer_voice_defaults_to_eloquence_like_star() {
        let s = Settings::default();
        assert_eq!(s.speech.prefer_voice.as_deref(), Some("eloquence"));
        assert_eq!(s.speech.voice, None);
    }

    #[test]
    fn no_voice_preference_survives_a_reload() {
        let (_d, store) = store();
        let mut s = Settings::default();
        s.speech.prefer_voice = None;
        store.save(&s).unwrap();
        let text = std::fs::read_to_string(store.paths().settings_file()).unwrap();
        assert!(text.contains("prefer_voice = \"\""), "{text}");
        assert_eq!(store.load().0.speech.prefer_voice, None);
        s.speech.prefer_voice = Some("david".into());
        store.save(&s).unwrap();
        assert_eq!(store.load().0.speech.prefer_voice.as_deref(), Some("david"));
    }

    // ---- tests/test_settings.py, ported (the star parity reference Part 3 §1.3) ----

    /// star test 1, `test_save_writes_valid_json`
    #[test]
    fn star_01_save_writes_valid_toml() {
        let (_d, store) = store();
        let mut s = Settings::default();
        s.display.theme = "contrast".into();
        store.save(&s).unwrap();
        let text = std::fs::read_to_string(store.paths().settings_file()).unwrap();
        let table: toml::Table = text.parse().unwrap();
        assert_eq!(table["display"]["theme"].as_str(), Some("contrast"));
    }

    /// star test 2, `test_save_leaves_no_temp_file_behind`
    #[test]
    fn star_02_save_leaves_no_temp_file_behind() {
        let (_d, store) = store();
        store.save(&Settings::default()).unwrap();
        assert_eq!(config_files(&store), vec!["settings.toml".to_owned()]);
    }

    /// star test 3, `test_save_is_atomic_never_truncates_existing`
    #[test]
    fn star_03_save_is_atomic_never_truncates_existing() {
        let (_d, store) = store();
        let mut s = Settings::default();
        for width in [111, 222] {
            s.display.wrap_width = width;
            store.save(&s).unwrap();
            let text = std::fs::read_to_string(store.paths().settings_file()).unwrap();
            assert!(text.parse::<toml::Table>().is_ok());
        }
        assert_eq!(store.load().0.display.wrap_width, 222);
        assert_eq!(config_files(&store), vec!["settings.toml".to_owned()]);
    }

    /// star test 4, `test_save_never_raises_on_unwritable_target`: the parent path is a
    /// regular file. textweaver returns the error instead of swallowing it,
    /// but never panics, and the target does not exist.
    #[test]
    fn star_04_save_on_unwritable_target_errors_without_panicking() {
        let dir = tempfile::tempdir().unwrap();
        let blocker = dir.path().join("config");
        std::fs::write(&blocker, "a file, not a directory").unwrap();
        let store = SettingsStore::new(Paths::under(dir.path()));
        assert!(store.save(&Settings::default()).is_err());
        assert!(!store.paths().settings_file().exists());
    }

    /// star test 5, `test_load_reads_preexisting_file`
    #[test]
    fn star_05_load_reads_preexisting_file() {
        let (_d, store) = store();
        write(
            &store,
            "[display]\ntheme = \"solarized\"\nwrap_width = 1234\n[speech]\nrate = 300\n",
        );
        let s = store.load().0;
        assert_eq!(s.display.theme, "solarized");
        assert_eq!(s.speech.rate, Rate::Wpm(300));
        assert_eq!(s.display.wrap_width, 1234);
        assert_eq!(s.speech.volume, Volume::default());
    }

    /// star test 6, `test_load_merges_nested_dict_with_defaults`. Deliberate change:
    /// star merged `speed_presets` one level deep with the defaults, so a
    /// default preset could never be removed (Part 3 §7 item 6). A stored
    /// table replaces the default table; other settings keep their defaults.
    #[test]
    fn star_06_nested_table_replaces_default_table() {
        let (_d, store) = store();
        write(&store, "[speech.speed_presets]\nskim = 999\n");
        let s = store.load().0;
        assert_eq!(s.speech.speed_presets.get("skim"), Some(&900), "clamped");
        assert_eq!(s.speech.speed_presets.get("normal"), None);
        assert_eq!(s.speech.rate.wpm(), 265);
    }

    /// star test 7, `test_load_missing_file_uses_defaults`
    #[test]
    fn star_07_load_missing_file_uses_defaults() {
        let (_d, store) = store();
        let (s, err) = store.load();
        assert_eq!(s.display.theme, "galaxy");
        assert!(err.is_none());
    }

    /// star test 8, `test_load_corrupt_file_falls_back_to_defaults`
    #[test]
    fn star_08_load_corrupt_file_falls_back_to_defaults() {
        let (_d, store) = store();
        write(&store, "{ this is not valid json ");
        assert_eq!(store.load().0.display.theme, "galaxy");
    }

    /// star test 9, `test_save_load_round_trip`
    #[test]
    fn star_09_save_load_round_trip() {
        let (_d, store) = store();
        let mut s = Settings::default();
        s.speech.rate = Rate::Wpm(275);
        s.library.folders = vec![PathBuf::from("/a"), PathBuf::from("/b")];
        store.save(&s).unwrap();
        let fresh = SettingsStore::new(store.paths().clone()).load().0;
        assert_eq!(fresh.speech.rate, Rate::Wpm(275));
        assert_eq!(fresh.library.folders, s.library.folders);
    }

    /// star test 10, `test_corrupt_settings_backed_up_and_reported`
    #[test]
    fn star_10_corrupt_settings_backed_up_and_reported() {
        let (_d, store) = store();
        let garbage = "{ this is not toml";
        write(&store, garbage);
        let loaded = store.load_detailed();
        assert_eq!(loaded.settings, Settings::default());
        let err = loaded.error.unwrap();
        assert!(err.to_lowercase().contains("reset"));
        let backups: Vec<String> = config_files(&store)
            .into_iter()
            .filter(|n| n.starts_with("settings.toml.corrupt-") && n.ends_with(".bak"))
            .collect();
        assert_eq!(backups.len(), 1);
        let bak = store.paths().config_dir.join(&backups[0]);
        assert_eq!(std::fs::read_to_string(bak).unwrap(), garbage);
        assert!(err.contains(&backups[0]));
    }

    /// star test 11, `test_clean_settings_have_no_load_error`
    #[test]
    fn star_11_clean_settings_have_no_load_error() {
        let (_d, store) = store();
        let loaded = store.load_detailed();
        assert!(loaded.error.is_none());
        assert!(loaded.warnings.is_empty());
        assert!(loaded.message().is_none());
    }

    // 12. `test_every_default_key_documented` checks star's
    // docs/configuration.md. Here every settings field carries rustdoc
    // (`missing_docs` is denied in CI), the equivalent guarantee.

    // ---- Fixes for star's settings bugs (Part 3 §7) ----

    #[test]
    fn one_bad_value_does_not_reset_the_rest() {
        let (_d, store) = store();
        write(
            &store,
            "[speech]\nrate = \"fast\"\nvolume = 40\n[display]\ntheme = \"nord\"\n",
        );
        let loaded = store.load_detailed();
        assert!(loaded.error.is_none());
        assert_eq!(loaded.settings.speech.rate, Rate::default());
        assert_eq!(loaded.settings.speech.volume, Volume::new(40));
        assert_eq!(loaded.settings.display.theme, "nord");
        assert_eq!(loaded.warnings, vec!["speech.rate has an invalid value"]);
        assert!(loaded.message().unwrap().contains("speech.rate"));
    }

    #[test]
    fn out_of_range_values_are_clamped_and_reported() {
        let (_d, store) = store();
        write(
            &store,
            "[speech]\nrate = 5000\npitch = 40\n[highlight]\nspeed = 9.0\nlead_words = -9\n",
        );
        let loaded = store.load_detailed();
        let s = &loaded.settings;
        assert_eq!(s.speech.rate.wpm(), Rate::MAX_WPM);
        assert_eq!(s.speech.pitch.semitones(), Pitch::MAX_SEMITONES);
        assert!((s.highlight.speed - 1.5).abs() < f32::EPSILON);
        assert_eq!(s.highlight.lead_words, -5);
        assert_eq!(loaded.warnings.len(), 4, "{:?}", loaded.warnings);
    }

    /// The highlight palette: an older file without one gets the starting
    /// palette (star's five colors, five different shapes); a written one
    /// loads, keeps its order, and round-trips; more than eight entries
    /// keep the first eight, and a nameless entry takes its color's name.
    #[test]
    fn highlight_palette_loads_and_is_kept_in_bounds() {
        let (_d, store) = store();
        write(
            &store,
            "[highlight]
color = \"yellow\"
",
        );
        let s = store.load_detailed().settings;
        assert_eq!(s.highlight.palette, default_palette());
        let shapes: std::collections::HashSet<_> =
            s.highlight.palette.iter().map(|e| e.shape).collect();
        assert_eq!(shapes.len(), 5, "no two starting entries share a shape");
        let colors: Vec<&str> = s
            .highlight
            .palette
            .iter()
            .map(|e| e.color.as_str())
            .collect();
        assert_eq!(colors, ["yellow", "green", "cyan", "pink", "orange"]);

        let mut file = String::from(
            "[highlight]
",
        );
        for i in 0..10 {
            file.push_str(&format!(
                "[[highlight.palette]]
name = \"n{i}\"
color = \"#00008{i}\"
shape = \"dotted\"
"
            ));
        }
        file.push_str(
            "[[highlight.palette]]
color = \"blue\"
",
        );
        write(&store, &file);
        let loaded = store.load_detailed();
        let p = &loaded.settings.highlight.palette;
        assert_eq!(p.len(), PALETTE_MAX);
        assert_eq!(p[0].name, "n0");
        assert_eq!(p[0].shape, HighlightShape::Dotted);
        assert_eq!(loaded.warnings.len(), 1, "{:?}", loaded.warnings);

        write(
            &store,
            "[[highlight.palette]]
color = \"blue\"
shape = \"brackets\"
",
        );
        let loaded = store.load_detailed();
        assert_eq!(loaded.settings.highlight.palette[0].name, "blue");
        store.save(&loaded.settings).unwrap();
        assert_eq!(
            store.load_detailed().settings.highlight.palette,
            loaded.settings.highlight.palette
        );
    }

    /// `Volume` deserializes as a bare number, so 150 got through before.
    #[test]
    fn volume_above_100_is_clamped_and_reported() {
        let (_d, store) = store();
        write(&store, "[speech]\nvolume = 150\n");
        let loaded = store.load_detailed();
        assert_eq!(loaded.settings.speech.volume, Volume::new(100));
        assert_eq!(
            loaded.warnings,
            vec!["speech.volume 150 is outside 0 to 100 percent; using 100"]
        );
    }

    #[test]
    fn long_pauses_are_clamped_and_zero_is_kept() {
        let (_d, store) = store();
        write(
            &store,
            "[speech]\npause_heading_ms = 10000\npause_paragraph_ms = 0\n",
        );
        let loaded = store.load_detailed();
        let sp = &loaded.settings.speech;
        assert_eq!(sp.pause_heading_ms, MAX_PAUSE_MS);
        assert_eq!(sp.pause_paragraph_ms, 0, "0 turns the pause off");
        assert_eq!(sp.pause_list_item_ms, 150);
        assert_eq!(
            loaded.warnings,
            vec!["speech.pause_heading_ms 10000 is outside 0 to 3000 milliseconds; using 3000"]
        );
    }

    #[test]
    fn non_table_section_and_non_utf8_file() {
        let (_d, store) = store();
        write(&store, "speech = 5\n");
        let loaded = store.load_detailed();
        assert!(loaded.error.is_none());
        assert_eq!(loaded.warnings, vec!["[speech] is not a table"]);

        std::fs::write(store.paths().settings_file(), [0xff, 0xfe, 0x00, 0x41]).unwrap();
        let loaded = store.load_detailed();
        assert!(loaded.error.unwrap().contains("reset"));
    }

    #[test]
    fn only_changed_values_are_written() {
        let (_d, store) = store();
        store.save(&Settings::default()).unwrap();
        let text = std::fs::read_to_string(store.paths().settings_file()).unwrap();
        let table: toml::Table = text.parse().unwrap();
        assert!(table.is_empty(), "defaults are not persisted: {text}");

        let mut s = Settings::default();
        s.speech.pitch = Pitch::Semitones(-2);
        store.save(&s).unwrap();
        let text = std::fs::read_to_string(store.paths().settings_file()).unwrap();
        let table: toml::Table = text.parse().unwrap();
        assert_eq!(table.len(), 1);
        assert_eq!(table["speech"].as_table().unwrap().len(), 1);
        assert_eq!(table["speech"]["pitch"].as_integer(), Some(-2));
        assert_eq!(store.load().0, s);
    }

    #[test]
    fn save_if_changed_skips_identical_settings() {
        let (_d, store) = store();
        let before = Settings::default();
        assert!(!store.save_if_changed(&before, &before).unwrap());
        assert!(!store.paths().settings_file().exists());
        let mut after = before.clone();
        after.speech.rate = Rate::Wpm(300);
        assert!(store.save_if_changed(&after, &before).unwrap());
        assert!(store.paths().settings_file().exists());
    }

    #[test]
    fn an_identical_save_does_not_write() {
        let (_d, store) = store();
        let mut s = Settings::default();
        s.speech.rate = Rate::Wpm(300);
        store.save(&s).unwrap();
        let file = store.paths().settings_file();
        let old = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000);
        std::fs::File::options()
            .write(true)
            .open(&file)
            .unwrap()
            .set_modified(old)
            .unwrap();
        store.save(&s).unwrap();
        assert_eq!(std::fs::metadata(&file).unwrap().modified().unwrap(), old);
        // A different value is written.
        s.speech.rate = Rate::Wpm(310);
        store.save(&s).unwrap();
        assert_ne!(std::fs::metadata(&file).unwrap().modified().unwrap(), old);
    }

    #[test]
    fn save_merged_keeps_settings_written_by_another_program() {
        let (_d2, empty) = store();
        let (_d, store) = store();
        let base = Settings::default();
        store.save(&base).unwrap();
        // Another program (tw library add) adds a folder.
        let mut outside = base.clone();
        outside
            .library
            .folders
            .push(PathBuf::from("Readings, Fall 2026"));
        store.save(&outside).unwrap();
        // This process changed only the rate since it loaded.
        let mut mine = base.clone();
        mine.speech.rate = Rate::Wpm(300);
        assert!(store.save_merged(&mine, &base).unwrap());
        let (now, _) = store.load();
        assert_eq!(now.speech.rate, Rate::Wpm(300));
        assert_eq!(
            now.library.folders,
            vec![PathBuf::from("Readings, Fall 2026")]
        );
        // A setting this process changed wins over the file's value.
        let mut again = mine.clone();
        again.library.folders = vec![PathBuf::from("Notes")];
        assert!(!store.save_merged(&again, &base).unwrap());
        assert_eq!(store.load().0.library.folders, vec![PathBuf::from("Notes")]);
        // With no file yet, everything is written.
        assert!(!empty.save_merged(&mine, &base).unwrap());
        assert_eq!(empty.load().0, mine);
    }

    #[test]
    fn loading_never_writes() {
        let (_d, store) = store();
        let _ = store.load();
        assert!(config_files(&store).is_empty());
    }

    #[test]
    fn engine_tables_default_round_trip_and_stay_minimal() {
        let s = Settings::default();
        assert_eq!(s.speech.eci.dictionaries, EciDictionaries::On);
        assert!(!s.speech.eci.code_factory, "Code Factory is opt-in");
        assert!(s.speech.sapi.onecore);
        assert_eq!(s.speech.apple.backend, AppleBackend::Auto);

        let (_d, store) = store();
        let mut s = Settings::default();
        s.speech.eci.code_factory = true;
        s.speech.eci.dictionaries = EciDictionaries::Path(PathBuf::from("dicts"));
        s.speech.sapi.onecore = false;
        s.speech.apple.backend = AppleBackend::NsSpeech;
        store.save(&s).unwrap();
        let text = std::fs::read_to_string(store.paths().settings_file()).unwrap();
        let table: toml::Table = text.parse().unwrap();
        let eci = table["speech"]["eci"].as_table().unwrap();
        assert_eq!(eci.len(), 2, "only changed keys: {text}");
        assert_eq!(eci["code_factory"].as_bool(), Some(true));
        assert_eq!(eci["dictionaries"].as_str(), Some("dicts"));
        assert_eq!(table["speech"]["sapi"]["onecore"].as_bool(), Some(false));
        assert_eq!(
            table["speech"]["apple"]["backend"].as_str(),
            Some("nsspeech")
        );
        assert_eq!(table["speech"].as_table().unwrap().len(), 3, "{text}");
        assert_eq!(store.load().0, s);

        // Only one engine key changed: the others are not written.
        let mut s = Settings::default();
        s.speech.eci.dictionaries = EciDictionaries::Off;
        store.save(&s).unwrap();
        let text = std::fs::read_to_string(store.paths().settings_file()).unwrap();
        assert!(text.contains("dictionaries = false"), "{text}");
        assert!(
            !text.contains("sapi") && !text.contains("code_factory"),
            "{text}"
        );
        assert_eq!(store.load().0, s);
    }

    #[test]
    fn engine_tables_read_leniently() {
        let (_d, store) = store();
        write(
            &store,
            "[speech]\nrate = 300\n[speech.eci]\ndictionaries = \"off\"\ncode_factory = \"yes please\"\nfuture = 1\n[speech.apple]\nbackend = \"avspeech\"\n",
        );
        let loaded = store.load_detailed();
        let s = &loaded.settings;
        assert_eq!(
            s.speech.rate,
            Rate::Wpm(300),
            "the rest of [speech] survives"
        );
        assert_eq!(s.speech.eci.dictionaries, EciDictionaries::Off);
        assert!(!s.speech.eci.code_factory);
        assert!(s.speech.eci.extra.contains_key("future"));
        assert_eq!(s.speech.apple.backend.backend_id(), Some("avspeech"));
        assert_eq!(
            loaded.warnings,
            vec!["speech.eci.code_factory has an invalid value"]
        );
        write(&store, "[speech.eci]\ndictionaries = true\n");
        assert_eq!(store.load().0.speech.eci.dictionaries, EciDictionaries::On);
    }

    /// Wave 5 (W5y): DECtalk, Piper, the per-voice rate and pitch, and the
    /// template author are typed settings; a removed setting is dropped.
    #[test]
    fn engine_sections_voice_params_author_and_removed_settings() {
        let (_d, store) = store();
        write(
            &store,
            "[speech]\nrate = 300\n\
             [speech.dectalk]\nlibrary = \"C:/dectalk/DECtalk.dll\"\n\
             [speech.espeak]\nhelper = \"never\"\n\
             [speech.piper]\nvoice = \"en_US-amy-medium\"\nphonemizer = \"rust\"\n\
             [speech.voice_params]\n\"sapi:David\" = { rate = 310, pitch = -1 }\n\"piper:x\" = { rate = 250 }\nbad = { rate = \"fast\" }\n\
             [reading_aids.font]\nsize_pt = 16\nfetch_missing = false\n\
             [editing]\nauthor = \"Ada Example\"\n",
        );
        let loaded = store.load_detailed();
        let s = &loaded.settings;
        assert_eq!(s.speech.rate, Rate::Wpm(300));
        assert_eq!(
            s.speech.dectalk.library.as_deref(),
            Some(std::path::Path::new("C:/dectalk/DECtalk.dll"))
        );
        assert_eq!(s.speech.espeak.helper, EspeakHelper::Never);
        assert_eq!(s.speech.piper.voice.as_deref(), Some("en_US-amy-medium"));
        assert_eq!(s.speech.piper.phonemizer, PiperPhonemizer::Rust);
        assert_eq!(s.speech.piper.voices, None);
        assert_eq!(
            s.speech.voice_params["sapi:David"],
            RememberedVoice {
                rate: 310,
                pitch: -1
            }
        );
        assert_eq!(s.speech.voice_params["piper:x"].pitch, 0);
        assert!(!s.speech.voice_params.contains_key("bad"));
        assert!(s.speech.extra.is_empty(), "{:?}", s.speech.extra);
        assert_eq!(
            loaded.warnings,
            vec!["speech.voice_params.bad has an invalid value"]
        );
        assert_eq!(s.reading_aids.font.size_pt, 16.0);
        // The old key loads under its new name.
        assert_eq!(s.authoring.author, "Ada Example");
        assert!(s.editing.extra.is_empty());
        store.save(s).unwrap();
        let text = std::fs::read_to_string(store.paths().settings_file()).unwrap();
        assert!(!text.contains("fetch_missing"), "{text}");
        assert!(text.contains("[speech.voice_params"), "{text}");
        assert!(
            text.contains("[authoring]") && !text.contains("[editing]"),
            "{text}"
        );
        assert_eq!(store.load().0, *s, "round trip");

        let mut t: toml::Table = "[reading_aids.font]\nfetch_missing = true\n[x]\ny = 1\n"
            .parse()
            .unwrap();
        assert_eq!(
            drop_removed_settings(&mut t),
            ["reading_aids.font.fetch_missing"]
        );
        assert!(t["reading_aids"]["font"].as_table().unwrap().is_empty());
        assert!(drop_removed_settings(&mut t).is_empty());
    }

    /// A renamed key keeps its value under the new name, in a loaded file
    /// and in an import; a value already under the new name wins (W6u).
    #[test]
    fn renamed_settings_keep_their_values() {
        const RENAMES: &[(&str, &str)] = &[
            ("display.colour", "highlight.color"),
            ("speech.speed", "speech.rate"),
        ];
        let mut t: toml::Table =
            "[display]\ncolour = \"yellow\"\n[speech]\nspeed = 300\nrate = 250\n"
                .parse()
                .unwrap();
        let done = rename_legacy_settings_with(&mut t, RENAMES);
        assert_eq!(done, RENAMES.to_vec());
        assert_eq!(t["highlight"]["color"].as_str(), Some("yellow"));
        assert!(t["display"].as_table().unwrap().get("colour").is_none());
        assert_eq!(t["speech"]["rate"].as_integer(), Some(250));
        let (s, _) = Settings::from_table(t);
        assert_eq!(s.highlight.color, "yellow");
        // Nothing is renamed in a file without old keys.
        let mut plain: toml::Table = "[display]\ntheme = \"nord\"\n".parse().unwrap();
        assert!(rename_legacy_settings(&mut plain).is_empty());
    }

    /// `reading.sync_conflict_policy` moved to `sync.position_policy` (the
    /// sync wave): every old value keeps its meaning, and the old key is
    /// not written back.
    #[test]
    fn the_sync_conflict_policy_moves_to_sync() {
        for (old, new) in [
            ("newest", PositionPolicy::Newest),
            ("highest_progress", PositionPolicy::Furthest),
            ("manual", PositionPolicy::Ask),
        ] {
            let t: toml::Table = format!("[reading]\nsync_conflict_policy = \"{old}\"\n")
                .parse()
                .unwrap();
            let (s, w) = Settings::from_table(t);
            assert!(w.is_empty(), "{w:?}");
            assert_eq!(s.sync.position_policy, new, "{old}");
            assert!(!s.reading.extra.contains_key("sync_conflict_policy"));
        }
        let (_d, store) = store();
        let mut s = Settings::default();
        s.sync.position_policy = PositionPolicy::Ask;
        s.sync.enabled = true;
        store.save(&s).unwrap();
        let text = std::fs::read_to_string(store.paths().settings_file()).unwrap();
        assert!(text.contains("[sync]"), "{text}");
        assert!(text.contains("position_policy = \"ask\""), "{text}");
        assert!(!text.contains("sync_conflict_policy"), "{text}");
        assert_eq!(store.load().0.sync, s.sync);
    }

    /// `[accessibility]` and `[keyboard] preset` are stored by name, only
    /// when changed, and a bad value falls back to the default alone.
    #[test]
    fn accessibility_settings_round_trip() {
        let (_d, store) = store();
        let d = Settings::default();
        assert_eq!(d.accessibility.mode, AccessMode::SelfVoicing);
        assert_eq!(d.accessibility.cursor, CursorPlacement::Follow);
        assert_eq!(d.keyboard.preset, KeymapPreset::Default);
        let mut s = d.clone();
        s.accessibility.mode = AccessMode::Hybrid;
        s.accessibility.cursor = CursorPlacement::Status;
        s.keyboard.preset = KeymapPreset::Classic;
        store.save(&s).unwrap();
        let text = std::fs::read_to_string(store.paths().settings_file()).unwrap();
        assert!(text.contains("mode = \"hybrid\""), "{text}");
        assert!(text.contains("cursor = \"status\""), "{text}");
        assert!(text.contains("preset = \"classic\""), "{text}");
        assert!(!text.contains("quiet_screen"), "{text}");
        assert_eq!(store.load().0, s);
        write(
            &store,
            "[accessibility]\nmode = \"loud\"\nquiet_screen = true\nsay_all = \"voice\"\n",
        );
        let loaded = store.load_detailed();
        let a = &loaded.settings.accessibility;
        assert_eq!(a.mode, AccessMode::SelfVoicing);
        assert_eq!(a.quiet_screen, QuietScreen::On);
        write(&store, "[accessibility]\nquiet_screen = false\n");
        assert_eq!(store.load().0.accessibility.quiet_screen, QuietScreen::Off);
        // Left out, it follows the mode: on in hybrid mode only.
        assert_eq!(d.accessibility.quiet_screen, QuietScreen::Auto);
        assert!(QuietScreen::Auto.resolve(true));
        assert!(!QuietScreen::Auto.resolve(false));
        assert!(QuietScreen::On.resolve(false));
        assert!(!QuietScreen::Off.resolve(true));
        assert_eq!(a.say_all, SayAll::Voice);
        assert_eq!(
            loaded.warnings,
            vec!["accessibility.mode has an invalid value"]
        );
    }

    #[test]
    fn character_keys_default_on_and_round_trip() {
        let (_d, store) = store();
        assert!(Settings::default().keyboard.character_keys);
        let mut s = Settings::default();
        s.keyboard.character_keys = false;
        store.save(&s).unwrap();
        let text = std::fs::read_to_string(store.paths().settings_file()).unwrap();
        assert!(
            text.contains("[keyboard]\ncharacter_keys = false"),
            "{text}"
        );
        assert!(!store.load().0.keyboard.character_keys);
    }

    #[test]
    fn map_tables_are_stored_whole() {
        let (_d, store) = store();
        let mut s = Settings::default();
        s.speech.speed_presets.insert("skim".into(), 400);
        store.save(&s).unwrap();
        assert_eq!(store.load().0.speech.speed_presets.len(), 4);
    }

    #[test]
    fn display_font_round_trips_and_is_clamped() {
        let (_d, store) = store();
        let mut s = Settings::default();
        s.reading_aids.font.family = "OpenDyslexic".into();
        s.reading_aids.font.size_pt = 20.0;
        s.reading_aids.font.weight = 700;
        store.save(&s).unwrap();
        let text = std::fs::read_to_string(store.paths().settings_file()).unwrap();
        assert!(
            text.contains(
                "[reading_aids.font]\nfamily = \"OpenDyslexic\"\nsize_pt = 20.0\nweight = 700"
            ),
            "{text}"
        );
        assert_eq!(store.load().0.reading_aids.font, s.reading_aids.font);
        // Out of range: clamped, with a warning naming the setting.
        std::fs::write(
            store.paths().settings_file(),
            "[reading_aids.font]\nfamily = \"Verdana\"\nsize_pt = 500.0\n",
        )
        .unwrap();
        let load = store.load_detailed();
        assert_eq!(load.settings.reading_aids.font.size_pt, 144.0);
        assert!(
            load.warnings
                .iter()
                .any(|w| w.starts_with("reading_aids.font")),
            "{:?}",
            load.warnings
        );
    }

    #[test]
    fn keymap_overrides_round_trip() {
        let (_d, store) = store();
        assert!(store.load_keymap().unwrap().is_empty());
        let mut o = KeymapOverrides::new();
        o.insert("next_sentence".into(), vec!["Alt+.".into(), ".".into()]);
        o.insert("stop".into(), vec![]);
        store.save_keymap(&o).unwrap();
        assert_eq!(store.load_keymap().unwrap(), o);
    }

    /// The owner's decisions of 2026-09-26: the screen-reader preset became the
    /// default (its id still reads), citations are skipped in continuous
    /// reading by default, and the preview does not reload by itself.
    #[test]
    fn phase2_e_settings() {
        let k: KeyboardSettings = toml::from_str("preset = \"screen-reader\"").unwrap();
        assert_eq!(k.preset, KeymapPreset::Default);
        let k: KeyboardSettings =
            toml::from_str("preset = \"classic\"\ndigit_row = \"azerty\"").unwrap();
        assert_eq!(k.preset, KeymapPreset::Classic);
        assert_eq!(k.digit_row, DigitRow::Azerty);
        let d = Settings::default();
        assert_eq!(d.reading.citations, CitationReading::Off);
        assert_eq!(d.preview.follow, PreviewFollow::Off);
        assert_eq!(d.preview.pane_delay_ms, 300);
        assert!(!d.reading_aids.difficult_words);
        let r: ReadingSettings = toml::from_str("citations = \"words\"").unwrap();
        assert_eq!(r.citations, CitationReading::Words);
        let (s, w) = Settings::from_table_unclamped(
            "[preview]\nfollow = \"typing\"\npane_delay_ms = 500\n"
                .parse()
                .unwrap(),
        );
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(s.preview.follow, PreviewFollow::Typing);
        assert_eq!(s.preview.pane_delay_ms, 500);
    }

    /// No folder is trusted with raw HTML in the preview until one is
    /// listed (security L2).
    #[test]
    fn preview_trusts_no_folder_by_default() {
        assert!(Settings::default().preview.trusted_folders.is_empty());
        let (s, w) = Settings::from_table_unclamped(
            "[preview]\ntrusted_folders = [\"notes\"]\n"
                .parse()
                .unwrap(),
        );
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(s.preview.trusted_folders, [PathBuf::from("notes")]);
    }

    /// The old `[preview] auto_reload` and `live` load as `follow`, and
    /// the next save writes only `follow`; a pause out of range is
    /// clamped (B1-p4).
    #[test]
    fn old_preview_keys_load_as_follow() {
        for (old, follow) in [
            ("auto_reload = false\nlive = true\n", PreviewFollow::Off),
            ("live = false\n", PreviewFollow::Off),
            ("auto_reload = true\n", PreviewFollow::Save),
            ("auto_reload = true\nlive = false\n", PreviewFollow::Save),
            ("auto_reload = true\nlive = true\n", PreviewFollow::Typing),
            ("auto_reload = true\nfollow = \"off\"\n", PreviewFollow::Off),
        ] {
            let (s, w) = Settings::from_table(format!("[preview]\n{old}").parse().unwrap());
            assert!(w.is_empty(), "{w:?}");
            assert_eq!(s.preview.follow, follow, "{old}");
            assert!(s.preview.extra.is_empty(), "{old}: {:?}", s.preview.extra);
        }
        let (_d, store) = store();
        let file = store.paths().settings_file();
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, "[preview]\nauto_reload = true\nlive = true\n").unwrap();
        let (s, _) = store.load();
        assert_eq!(s.preview.follow, PreviewFollow::Typing);
        store.save(&s).unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("follow = \"typing\""), "{text}");
        assert!(
            !text.contains("auto_reload") && !text.contains("live"),
            "{text}"
        );
        let (s, w) = Settings::from_table("[preview]\npane_delay_ms = 20\n".parse().unwrap());
        assert_eq!(s.preview.pane_delay_ms, 100);
        assert_eq!(
            w,
            vec!["preview.pane_delay_ms 20 is outside 100 to 3000 milliseconds; using 100"]
        );
    }

    #[test]
    fn lexicon_stats_and_interface_sections() {
        let d = Settings::default();
        assert!(d.stats.enabled);
        assert_eq!(d.interface.language, "en");
        assert!(d.lexicon.glossary.is_none() && d.lexicon.data_file.is_none());
        // Defaults are not written.
        assert!(!d.to_minimal_toml().unwrap().contains("[stats]"));
        let (s, w) = Settings::from_table(
            "[stats]\nenabled = false\n[interface]\nlanguage = \"en-XA\"\n\
             [lexicon]\nglossary = \"g.txt\"\nfuture = 1\n"
                .parse()
                .unwrap(),
        );
        assert!(w.is_empty(), "{w:?}");
        assert!(!s.stats.enabled);
        assert_eq!(s.interface.language, "en-XA");
        assert_eq!(
            s.lexicon.glossary.as_deref(),
            Some(std::path::Path::new("g.txt"))
        );
        let text = s.to_minimal_toml().unwrap();
        assert!(
            text.contains("enabled = false") && text.contains("future = 1"),
            "{text}"
        );
        let (_, w) = Settings::from_table("[stats]\nenabled = 3\n".parse().unwrap());
        assert_eq!(w, ["stats.enabled has an invalid value"]);
    }

    /// `[summary] sentences` and `[reading_aids] difficult_definitions`
    /// (W5s, ADR-0037): five sentences and no definitions by default, kept
    /// when set, and a count outside 1 to 50 clamped with a warning.
    #[test]
    fn summary_and_difficult_definitions() {
        let d = Settings::default();
        assert_eq!(d.summary.sentences, 5);
        assert!(!d.reading_aids.difficult_definitions);
        let text = d.to_minimal_toml().unwrap();
        assert!(!text.contains("[summary]"), "{text}");
        let (s, w) = Settings::from_table(
            "[summary]\nsentences = 9\n[reading_aids]\ndifficult_definitions = true\n"
                .parse()
                .unwrap(),
        );
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(s.summary.sentences, 9);
        assert!(s.reading_aids.difficult_definitions);
        let text = s.to_minimal_toml().unwrap();
        assert!(
            text.contains("sentences = 9") && text.contains("difficult_definitions = true"),
            "{text}"
        );
        let (s, w) = Settings::from_table("[summary]\nsentences = 0\n".parse().unwrap());
        assert_eq!(w, ["summary.sentences 0 is outside 1 to 50; using 1"]);
        assert_eq!(s.summary.sentences, 1);
        let (s, _) = Settings::from_table("[summary]\nsentences = 500\n".parse().unwrap());
        assert_eq!(s.summary.sentences, 50);
    }

    /// `[speech.cw] sidetone_hz`: 600 like the CW tone by default, kept
    /// apart from it when set, and held to the tone's range.
    #[test]
    fn cw_sidetone_pitch_is_its_own_setting() {
        let d = Settings::default();
        assert_eq!((d.speech.cw.sidetone_hz, d.speech.cw.tone_hz), (600, 600));
        let (s, w) = Settings::from_table(
            "[speech.cw]\ntone_hz = 700\nsidetone_hz = 450\n"
                .parse()
                .unwrap(),
        );
        assert!(w.is_empty(), "{w:?}");
        assert_eq!((s.speech.cw.tone_hz, s.speech.cw.sidetone_hz), (700, 450));
        let text = s.to_minimal_toml().unwrap();
        assert!(text.contains("sidetone_hz = 450"), "{text}");
        let (s, w) = Settings::from_table("[speech.cw]\nsidetone_hz = 100\n".parse().unwrap());
        assert_eq!(
            w,
            ["speech.cw.sidetone_hz 100 is outside 200 to 1500 hertz; using 200"]
        );
        assert_eq!(s.speech.cw.sidetone_hz, 200);
        let (s, _) = Settings::from_table("[speech.cw]\nsidetone_hz = 4000\n".parse().unwrap());
        assert_eq!(s.speech.cw.sidetone_hz, 1500);
    }

    /// `[speech.cw] tree_view`, `tree_zoom` and `tree_direction` (beta 7,
    /// the tree's size): a zoom off the steps goes to the nearest step,
    /// within 75 to 300, with a line; a value of the wrong kind falls back
    /// to its default without resetting the rest.
    #[test]
    fn code_tree_values_are_corrected() {
        for (written, kept) in [(130, 125), (10, 75), (9999, 300), (150, 150)] {
            let (s, w) = Settings::from_table(
                format!("[speech.cw]\ntree_zoom = {written}\n")
                    .parse()
                    .unwrap(),
            );
            assert_eq!(s.speech.cw.tree_zoom, kept, "{written}");
            assert_eq!(w.is_empty(), written == kept, "{written}: {w:?}");
        }
        let (s, w) = Settings::from_table(
            "[speech.cw]\ntree_zoom = \"big\"\ntree_view = \"sideways\"\ntree_direction = 3\nwpm = 25\n"
                .parse()
                .unwrap(),
        );
        assert_eq!(s.speech.cw.tree_zoom, CW_TREE_ZOOM.2);
        assert_eq!(s.speech.cw.tree_view, CwTreeViewMode::Whole);
        assert_eq!(s.speech.cw.tree_direction, CwTreeDirection::Auto);
        assert_eq!(s.speech.cw.wpm, 25, "the rest is kept");
        assert_eq!(w.len(), 3, "{w:?}");
        let (s, w) = Settings::from_table(
            "[speech.cw]\ntree_view = \"follow\"\ntree_direction = \"down\"\n"
                .parse()
                .unwrap(),
        );
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(s.speech.cw.tree_view, CwTreeViewMode::Follow);
        assert_eq!(s.speech.cw.tree_direction, CwTreeDirection::Down);
    }

    /// `[speech.cw] keying_wpm` (beta 7, the keyer spec's R30; one row
    /// since wave 4): a file that sets nothing keys at 12 (B3); `"same"`
    /// keys at the character speed; 3 becomes 5 and 90 becomes 60, each
    /// said. Every combination of the old `keying_follows` keeps its
    /// meaning.
    #[test]
    fn keying_speed_values_are_corrected() {
        let load = |text: &str| Settings::from_table(text.parse().unwrap());
        let (s, w) = load("[speech.cw]\nwpm = 25\n");
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(s.speech.cw.keying_wpm, CwOrSame::Own(CW_KEYING_START_WPM));
        assert_eq!(s.speech.cw.keying_speed(), 12);
        let (s, w) = load("[speech.cw]\nwpm = 25\nkeying_wpm = \"same\"\n");
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(s.speech.cw.keying_wpm, CwOrSame::Same);
        assert_eq!(s.speech.cw.keying_speed(), 25);
        let text = toml::to_string(&s).unwrap();
        assert!(text.contains("keying_wpm = \"same\""), "{text}");
        // The old switch, in every combination with the number; neither set
        // is the first case above (12, by K1). Following off with no number
        // keeps the old default, 20, so the file's meaning is unchanged.
        for (old, wpm, speed) in [
            (
                "keying_follows = true\nkeying_wpm = 15\n",
                CwOrSame::Same,
                25,
            ),
            ("keying_follows = true\n", CwOrSame::Same, 25),
            (
                "keying_follows = false\nkeying_wpm = 15\n",
                CwOrSame::Own(15),
                15,
            ),
            (
                "keying_follows = false\n",
                CwOrSame::Own(OLD_KEYING_WPM),
                20,
            ),
        ] {
            let (s, w) = load(&format!("[speech.cw]\nwpm = 25\n{old}"));
            assert!(w.is_empty(), "{old}: {w:?}");
            assert_eq!(s.speech.cw.keying_wpm, wpm, "{old}");
            assert_eq!(s.speech.cw.keying_speed(), speed, "{old}");
            assert!(!s.speech.cw.extra.contains_key("keying_follows"), "{old}");
            let text = toml::to_string(&s).unwrap();
            assert!(!text.contains("keying_follows"), "{text}");
        }
        let (s, w) = load("[speech.cw]\nkeying_wpm = 3\n");
        assert_eq!(
            w,
            ["speech.cw.keying_wpm 3 is outside 5 to 60 words per minute; using 5"]
        );
        assert_eq!(s.speech.cw.keying_speed(), 5);
        let (s, _) = load("[speech.cw]\nkeying_wpm = 90\n");
        assert_eq!(s.speech.cw.keying_wpm, CwOrSame::Own(CW_MAX_KEYING_WPM));
        // Another word is not `same`: the default, with a line.
        let (s, w) = load("[speech.cw]\nkeying_wpm = \"fast\"\n");
        assert_eq!(s.speech.cw.keying_wpm, CwOrSame::Own(CW_KEYING_START_WPM));
        assert_eq!(w.len(), 1, "{w:?}");
        let (s, w) = Settings::from_table(
            "[speech.cw]\nkeyer_weight = 90\nword_gap = 2\nkeyer = \"single_lever\"\n"
                .parse()
                .unwrap(),
        );
        assert_eq!(
            w,
            [
                "speech.cw.keyer_weight 90 is outside 25 to 75 percent; using 75",
                "speech.cw.word_gap 2 is outside 4 to 20 units; using 4",
            ]
        );
        assert_eq!(s.speech.cw.keyer, CwKeyer::SingleLever);
    }

    /// `[speech.cw] keyer_memory` was a switch before beta 7 and is a
    /// choice now (wave 4, K6): false becomes off, true or absent both,
    /// and every choice is kept as written; the engine gets its two
    /// memories from it.
    #[test]
    fn keyer_memory_switch_becomes_a_choice() {
        let load = |text: &str| Settings::from_table(text.parse().unwrap());
        let (s, w) = load("[speech.cw]\nkeyer_memory = false\n");
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(s.speech.cw.keyer_memory, CwMemory::Off);
        assert!(!s.speech.cw.extra.contains_key("keyer_memory"));
        let (s, _) = load("[speech.cw]\nkeyer_memory = true\n");
        assert_eq!(s.speech.cw.keyer_memory, CwMemory::Both);
        let (s, _) = load("[speech.cw]\nwpm = 20\n");
        assert_eq!(s.speech.cw.keyer_memory, CwMemory::Both);
        for (written, memory, dit, dah) in [
            ("both", CwMemory::Both, true, true),
            ("dit", CwMemory::Dit, true, false),
            ("dah", CwMemory::Dah, false, true),
            ("off", CwMemory::Off, false, false),
        ] {
            let (s, w) = load(&format!("[speech.cw]\nkeyer_memory = \"{written}\"\n"));
            assert!(w.is_empty(), "{w:?}");
            assert_eq!(s.speech.cw.keyer_memory, memory);
            assert_eq!((memory.dit(), memory.dah()), (dit, dah), "{written}");
            let text = toml::to_string(&s).unwrap();
            assert!(
                text.contains(&format!("keyer_memory = \"{written}\"")),
                "{text}"
            );
        }
        let mut table: toml::Table = "[speech]\nrate = 300\n".parse().unwrap();
        assert!(!migrate_keyer_memory(&mut table));
        assert!(
            !REMOVED_SETTINGS
                .iter()
                .any(|(p, _)| *p == "speech.cw.keyer_memory")
        );
    }

    /// The keying comfort settings (beta 7, wave 4): defaults that keep
    /// today's keying, and values out of range or off their steps fixed
    /// and said.
    #[test]
    fn keying_comfort_values_are_corrected() {
        let cw = CwSettings::default();
        assert_eq!((cw.keyer_dah, cw.letter_gap), (3.0, 2.0));
        assert_eq!((cw.repeat_pause_ms, cw.contact_filter_ms), (0, 0));
        assert_eq!(cw.decoder_patience, CwPatience::Normal);
        assert_eq!(
            (cw.sidetone_edge_ms, cw.sidetone_level),
            (5, CwOrSame::Same)
        );
        assert_eq!(cw.sidetone_level(), cw.volume);
        assert!(!cw.profile_per_input);
        assert!(cw.profiles.is_empty() && !cw.keying_speed_from_hand);
        assert_eq!(cw.volume, 50, "the sidetone keeps today's level");
        let (s, w) = Settings::from_table(
            "[speech.cw]\nkeyer_dah = 3.14\nletter_gap = 9.0\nrepeat_pause_ms = 124\n\
             contact_filter_ms = 40\nsidetone_edge_ms = 1\nsidetone_level = 120\n"
                .parse()
                .unwrap(),
        );
        let cw = &s.speech.cw;
        assert_eq!((cw.keyer_dah, cw.letter_gap), (3.1, 6.0));
        assert_eq!((cw.repeat_pause_ms, cw.contact_filter_ms), (120, 30));
        assert_eq!(
            (cw.sidetone_edge_ms, cw.sidetone_level),
            (2, CwOrSame::Own(100))
        );
        assert_eq!(cw.sidetone_level(), 100);
        assert_eq!(w.len(), 6, "{w:?}");
        assert!(
            w.iter().any(|l| l.starts_with("speech.cw.keyer_dah 3.14")),
            "{w:?}"
        );
        let (s, w) = Settings::from_table(
            "[speech.cw]\nkeyer_dah = 3.5\nletter_gap = 4.5\ndecoder_patience = \"loose\"\n"
                .parse()
                .unwrap(),
        );
        assert!(w.is_empty(), "{w:?}");
        assert_eq!((s.speech.cw.keyer_dah, s.speech.cw.letter_gap), (3.5, 4.5));
        assert_eq!(s.speech.cw.decoder_patience, CwPatience::Loose);
        assert_eq!(cw_stepped(f64::NAN, CW_DAH_RANGE, 0.1), 3.0);
        assert_eq!(cw_stepped(2.0, CW_DAH_RANGE, 0.1), 2.5);
    }

    /// Tap keying (beta 8): both keys hold by default, the pause is 400
    /// milliseconds, values off their steps or out of range are fixed and
    /// said, and the actions are read and written by name.
    #[test]
    fn tap_keying_values_are_read_and_corrected() {
        let cw = CwSettings::default();
        assert_eq!(
            (cw.keys_dit_action, cw.keys_dah_action),
            (CwKeyAction::Hold, CwKeyAction::Hold)
        );
        assert_eq!(cw.tap_letter_pause_ms, 400);
        let (s, w) = Settings::from_table(
            "[speech.cw]\nkeys_dit_action = \"tap\"\ntap_letter_pause_ms = 1490\n"
                .parse()
                .unwrap(),
        );
        assert_eq!(s.speech.cw.keys_dit_action, CwKeyAction::Tap);
        assert_eq!(s.speech.cw.keys_dah_action, CwKeyAction::Hold);
        assert_eq!(s.speech.cw.tap_letter_pause_ms, 1500);
        assert_eq!(w.len(), 1, "{w:?}");
        assert!(
            w[0].starts_with("speech.cw.tap_letter_pause_ms 1490"),
            "{w:?}"
        );
        for (written, want) in [(10, 150), (5000, 1500), (420, 400), (425, 450), (650, 650)] {
            let (s, _) = Settings::from_table(
                format!("[speech.cw]\ntap_letter_pause_ms = {written}\n")
                    .parse()
                    .unwrap(),
            );
            assert_eq!(s.speech.cw.tap_letter_pause_ms, want, "{written}");
        }
        let text = toml::to_string(&s).unwrap();
        assert!(text.contains("keys_dit_action = \"tap\""), "{text}");
        assert!(text.contains("keys_dah_action = \"hold\""), "{text}");
    }

    /// `[speech.cw.profiles]` round-trips, and a profile missing fields
    /// takes the defaults.
    #[test]
    fn key_profiles_round_trip() {
        let mut s = Settings::default();
        let mut p = s.speech.cw.key_profile();
        p.keying_wpm = CwOrSame::Own(18);
        p.keyer = CwKeyer::IambicA;
        s.speech.cw.profiles.insert("keys".into(), p);
        p.keying_wpm = CwOrSame::Same;
        s.speech.cw.profiles.insert("mouse".into(), p);
        let text = toml::to_string(&s).unwrap();
        let (back, w) = Settings::from_table(text.parse().unwrap());
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(back.speech.cw.profiles["mouse"], p);
        p.keying_wpm = CwOrSame::Own(18);
        assert_eq!(back.speech.cw.profiles["keys"], p);
        let (s, w) = Settings::from_table(
            "[speech.cw.profiles.mouse]\nkeying_wpm = 9\n"
                .parse()
                .unwrap(),
        );
        assert!(w.is_empty(), "{w:?}");
        let p = s.speech.cw.profiles["mouse"];
        assert_eq!(p.keying_wpm, CwOrSame::Own(9));
        assert_eq!(p.keyer, CwKeyer::IambicB);
        assert_eq!(p.settings().len(), 8);
    }

    /// `[speech.cw] code_*` and the Shift pairs (beta 7, the typing
    /// spec's T55): a bad code or pair list goes back to its default with
    /// a line; a good code is kept in words; an empty code is kept (off).
    #[test]
    fn cw_codes_and_pairs_keep_their_shape() {
        let d = CwSettings::default();
        assert_eq!(d.code_enter, "dit dah dah dit dit dah");
        assert!(cw_shift_pairs_shaped(&d.code_shift_signs));
        assert_eq!(d.code_shift_signs.split_whitespace().count(), 8);
        let (s, w) = Settings::from_table(
            "[speech.cw]\ncode_backspace = \"-..-- \"\ncode_space = \"\"\n\
             code_shift = \"DIT dah Dah dah dit\"\ncode_enter = \"dit hello\"\n\
             code_escape = \"dit dit dit dit dit dit dit dit dit dit\"\n\
             code_shift_figures = \"3# 55%\"\n"
                .parse()
                .unwrap(),
        );
        assert_eq!(s.speech.cw.code_backspace, "dah dit dit dah dah");
        assert_eq!(s.speech.cw.code_space, "");
        assert_eq!(s.speech.cw.code_shift, "dit dah dah dah dit");
        assert_eq!(s.speech.cw.code_enter, CW_CODE_ENTER);
        assert_eq!(s.speech.cw.code_escape, CW_CODE_ESCAPE);
        assert_eq!(s.speech.cw.code_shift_figures, CW_SHIFT_FIGURES);
        assert_eq!(w.len(), 3, "{w:?}");
        assert!(
            w[0].starts_with("speech.cw.code_enter \"dit hello\" is not dits and dahs; using dit"),
            "{w:?}"
        );
        assert!(w[2].starts_with("speech.cw.code_shift_figures"), "{w:?}");
        assert_eq!(cw_code_in_words(". - ."), Some("dit dah dit".into()));
        assert_eq!(cw_code_in_words("dit-dah"), None);
        assert!(!cw_shift_pairs_shaped("ab cde"));
        assert!(cw_shift_pairs_shaped(""));
    }

    /// "Off" in any letter case is read as "off", saved as "off", and
    /// keeps no name: it is never an input called "Off".
    #[test]
    fn midi_off_in_any_letter_case_is_off() {
        for written in ["OFF", "Off", " oFF "] {
            let toml =
                format!("[speech.cw]\nmidi_input = \"{written}\"\nmidi_input_name = \"Takeoff\"\n");
            let (s, w) = Settings::from_table(toml.parse().unwrap());
            assert!(w.is_empty(), "{w:?}");
            assert!(s.speech.cw.midi_off(), "{written:?}");
            assert_eq!(s.speech.cw.midi_input, CW_MIDI_OFF, "{written:?}");
            assert_eq!(s.speech.cw.midi_input_name, "", "{written:?}");
        }
        assert!(CwSettings::is_midi_off("OFF"));
        assert!(!CwSettings::is_midi_off("Takeoff"));
        assert!(!CwSettings::is_midi_off("off-board"));
    }

    /// `[speech.cw] midi_input = "off"` keeps no name, and the new keys
    /// load with today's defaults from an old file.
    #[test]
    fn new_keying_settings_load_with_their_defaults() {
        let (s, w) = Settings::from_table(
            "[speech.cw]\nmidi_input = \" off \"\nmidi_input_name = \"CTR2-MIDI\"\n"
                .parse()
                .unwrap(),
        );
        assert!(w.is_empty(), "{w:?}");
        assert!(s.speech.cw.midi_off());
        assert_eq!(s.speech.cw.midi_input_name, "");
        let cw = &s.speech.cw;
        assert_eq!(cw.keys_preset, CwKeys::ControlAndBrackets);
        assert_eq!(
            (cw.keys_dit.as_str(), cw.keys_dah.as_str()),
            ("BracketLeft", "BracketRight")
        );
        assert!(!cw.mouse_keying && cw.extended_codes && cw.auto_space);
        assert_eq!(cw.keyer_memory, CwMemory::Both);
        assert_eq!(cw.typing_in, CwTypingIn::Everywhere);
        assert_eq!(cw.practice_mode, CwPracticeModeChoice::Copy);
        assert_eq!(cw.practice_send_pause_ms, 3000);
        assert!(cw.tree_sound && !cw.tree_lesson_only);
        assert!(cw.sidetone_low_delay, "the sidetone's small buffer is on");
        let (s, w) = Settings::from_table(
            "[speech.cw]\npractice_send_pause_ms = 200\n"
                .parse()
                .unwrap(),
        );
        assert_eq!(
            w,
            [
                "speech.cw.practice_send_pause_ms 200 is outside 1000 to 10000 milliseconds; using 1000"
            ]
        );
        assert_eq!(s.speech.cw.practice_send_pause_ms, 1000);
    }

    /// The learning settings (beta 7): the switch and its mark are off,
    /// the new practice settings have their defaults, a group of 1 is
    /// kept, and a value out of range is brought back with a warning.
    #[test]
    fn learning_settings_load_with_their_defaults_and_ranges() {
        let d = Settings::default().speech.cw;
        assert!(!d.learning && !d.learning_explicit);
        assert_eq!(d.practice_mode, CwPracticeModeChoice::Copy);
        assert_eq!(d.practice_listen_pause_ms, 1300);
        assert_eq!(d.practice_order, CwPracticeOrder::Lcwo);
        assert_eq!(d.practice_order_custom, "");
        assert_eq!(d.practice_session_minutes, 15);
        let (s, w) = Settings::from_table(
            "[speech.cw]\nlearning = true\nlearning_explicit = true\npractice_group = 1\npractice_mode = \"echo\"\npractice_order = \"cwa\"\npractice_order_custom = \"kmr\"\npractice_session_minutes = 0\n"
                .parse()
                .unwrap(),
        );
        assert!(w.is_empty(), "{w:?}");
        let cw = &s.speech.cw;
        assert!(cw.learning && cw.learning_explicit);
        assert_eq!(cw.practice_group, 1);
        assert_eq!(cw.practice_mode, CwPracticeModeChoice::Echo);
        assert_eq!(cw.practice_order, CwPracticeOrder::Cwa);
        assert_eq!(cw.practice_order_custom, "kmr");
        assert_eq!(cw.practice_session_minutes, 0);
        let (s, w) = Settings::from_table(
            "[speech.cw]\npractice_group = 0\npractice_listen_pause_ms = 100\npractice_session_minutes = 90\n"
                .parse()
                .unwrap(),
        );
        assert_eq!(
            w,
            [
                "speech.cw.practice_group 0 is outside 1 to 10 characters; using 1",
                "speech.cw.practice_listen_pause_ms 100 is outside 200 to 5000 milliseconds; using 200",
                "speech.cw.practice_session_minutes 90 is outside 0 to 60 minutes; using 60",
            ]
        );
        let cw = &s.speech.cw;
        assert_eq!(cw.practice_group, 1);
        assert_eq!(cw.practice_listen_pause_ms, 200);
        assert_eq!(cw.practice_session_minutes, 60);
        // The record keeps two ways: echo is sending, listening keeps none.
        assert_eq!(
            CwPracticeModeChoice::Echo.recorded(),
            Some(CwPracticeMode::Send)
        );
        assert_eq!(CwPracticeModeChoice::Listen.recorded(), None);
        assert_eq!(
            CwPracticeModeChoice::Copy.recorded(),
            Some(CwPracticeMode::Copy)
        );
    }

    /// `[interface] rtl` and `[speech] voices_by_language` (W4d): `auto`
    /// and no voices by default, kept when set, and a bad value warns.
    #[test]
    fn interface_rtl_and_voices_by_language() {
        let d = Settings::default();
        assert_eq!(d.interface.rtl, RtlDisplay::Auto);
        assert!(d.speech.voices_by_language.is_empty());
        let (s, w) = Settings::from_table(
            "[interface]\nlanguage = \"es\"\nrtl = \"on\"\n\
             [speech.voices_by_language]\nes = \"eci:es\"\nfr = \"sapi:Hortense\"\n"
                .parse()
                .unwrap(),
        );
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(s.interface.rtl, RtlDisplay::On);
        assert_eq!(s.speech.voices_by_language["es"], "eci:es");
        assert_eq!(s.speech.voices_by_language.len(), 2);
        let text = s.to_minimal_toml().unwrap();
        assert!(
            text.contains("rtl = \"on\"") && text.contains("es = \"eci:es\""),
            "{text}"
        );
        let (s, w) = Settings::from_table("[interface]\nrtl = \"sideways\"\n".parse().unwrap());
        assert_eq!(w, ["interface.rtl has an invalid value"]);
        assert_eq!(s.interface.rtl, RtlDisplay::Auto);
    }

    /// `[gui] announce` (ADR-0028): the live region by default, `uia` when
    /// set, and a bad value warns and keeps the live region.
    #[test]
    fn gui_section() {
        let d = Settings::default();
        assert_eq!(d.gui.announce, GuiAnnounce::Live);
        assert!(!d.to_minimal_toml().unwrap().contains("[gui]"));
        let (s, w) = Settings::from_table("[gui]\nannounce = \"uia\"\n".parse().unwrap());
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(s.gui.announce, GuiAnnounce::Uia);
        let text = s.to_minimal_toml().unwrap();
        assert!(
            text.contains("[gui]") && text.contains("announce = \"uia\""),
            "{text}"
        );
        let (s, w) = Settings::from_table("[gui]\nannounce = \"loud\"\n".parse().unwrap());
        assert_eq!(w, ["gui.announce has an invalid value"]);
        assert_eq!(s.gui.announce, GuiAnnounce::Live);
    }

    /// `[gui] header` and `[gui] toolbar` (W9b-n): both shown by default
    /// and not written then; hidden, they are written and read back.
    #[test]
    fn gui_bars_are_shown_by_default_and_round_trip() {
        let d = Settings::default();
        assert!(d.gui.header && d.gui.toolbar);
        let text = d.to_minimal_toml().unwrap();
        assert!(
            !text.contains("header") && !text.contains("toolbar"),
            "{text}"
        );
        let (s, w) = Settings::from_table("[gui]\ntoolbar = false\n".parse().unwrap());
        assert!(w.is_empty(), "{w:?}");
        assert!(s.gui.header && !s.gui.toolbar);
        let text = s.to_minimal_toml().unwrap();
        assert!(text.contains("toolbar = false"), "{text}");
        let (back, _) = Settings::from_table(text.parse().unwrap());
        assert_eq!(back.gui, s.gui);
    }

    /// `[gui] header_buttons` and `toolbar_buttons` (B1-cb): the defaults
    /// are not written; a choice, unknown ids included, is written and
    /// read back in order.
    #[test]
    fn gui_button_lists_default_and_round_trip() {
        let d = Settings::default();
        assert_eq!(d.gui.header_buttons, DEFAULT_HEADER_BUTTONS);
        assert_eq!(d.gui.toolbar_buttons, DEFAULT_TOOLBAR_BUTTONS);
        assert!(d.gui.toolbar_buttons.contains(&"next_paragraph".to_owned()));
        let text = d.to_minimal_toml().unwrap();
        assert!(!text.contains("_buttons"), "{text}");
        let (s, w) = Settings::from_table(
            "[gui]
toolbar_buttons = [\"stop\", \"from_the_future\", \"play_pause\"]
"
            .parse()
            .unwrap(),
        );
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(
            s.gui.toolbar_buttons,
            ["stop", "from_the_future", "play_pause"]
        );
        assert_eq!(s.gui.header_buttons, DEFAULT_HEADER_BUTTONS);
        let text = s.to_minimal_toml().unwrap();
        assert!(text.contains("from_the_future"), "{text}");
        assert!(!text.contains("header_buttons"), "{text}");
        let (back, _) = Settings::from_table(text.parse().unwrap());
        assert_eq!(back.gui, s.gui);
    }

    /// `[gui] auto_hide_menu` (W8a-m): on by default and not written
    /// then; a saved `false` is kept, written, and read back.
    #[test]
    fn gui_auto_hide_menu_round_trips() {
        let d = Settings::default();
        assert!(d.gui.auto_hide_menu);
        assert!(!d.to_minimal_toml().unwrap().contains("auto_hide_menu"));
        let (s, w) = Settings::from_table("[gui]\nauto_hide_menu = false\n".parse().unwrap());
        assert!(w.is_empty(), "{w:?}");
        assert!(!s.gui.auto_hide_menu);
        let text = s.to_minimal_toml().unwrap();
        assert!(text.contains("auto_hide_menu = false"), "{text}");
        let (back, w) = Settings::from_table(text.parse().unwrap());
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(back.gui, s.gui);
    }

    /// `[gui] sidebar` (Wave 8d): off by default and not written then; a
    /// panel is written and read back; a bad value warns and stays off.
    #[test]
    fn gui_sidebar_round_trips() {
        let d = Settings::default();
        assert_eq!(d.gui.sidebar, GuiSidebar::Off);
        assert!(!d.to_minimal_toml().unwrap().contains("sidebar"));
        for (name, panel) in [
            ("contents", GuiSidebar::Contents),
            ("notes", GuiSidebar::Notes),
        ] {
            let (s, w) =
                Settings::from_table(format!("[gui]\nsidebar = \"{name}\"\n").parse().unwrap());
            assert!(w.is_empty(), "{w:?}");
            assert_eq!(s.gui.sidebar, panel);
            let text = s.to_minimal_toml().unwrap();
            assert!(text.contains(&format!("sidebar = \"{name}\"")), "{text}");
        }
        let (s, w) = Settings::from_table("[gui]\nsidebar = \"left\"\n".parse().unwrap());
        assert_eq!(w, ["gui.sidebar has an invalid value"]);
        assert_eq!(s.gui.sidebar, GuiSidebar::Off);
    }
}

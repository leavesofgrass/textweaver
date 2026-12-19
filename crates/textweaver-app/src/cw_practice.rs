//! CW (Morse code) practice: Koch-method lessons, random character, word,
//! call sign and document drills, copied or sent, and a record of the
//! characters missed.
//!
//! - **Four ways to practice** (`[speech.cw] practice_mode`, stepped
//!   through by the command "Practice mode"). Copying: a group is sent in
//!   Morse code and the learner types or keys what they heard. Sending: a
//!   group is shown and the learner keys it. Listening (`cw_listen`): a
//!   group is sent, then after `practice_listen_pause_ms` its answer is
//!   said; nothing is typed or scored, Enter or Space sends it again.
//!   Echo (`cw_echo`): a group is sent and not shown, and the learner keys
//!   it back once it has sounded; it is judged and kept as sending, and
//!   never moves the lesson. Listening and echo need a speaking voice, so
//!   they are refused while CW is the speech engine. Every drill works
//!   every way, and a round keeps the way it started with.
//! - **The character order** (`practice_order`): Learn CW Online's, CW
//!   Academy's, or the learner's own (`practice_order_custom`; fewer than
//!   2 usable characters falls back to Learn CW Online's). Each order
//!   keeps its lesson; the Koch and random character drills, the
//!   weighting and the tree's lesson view follow the order in use, and
//!   "Choose the Koch lesson" (`cw_lesson`) sets its lesson.
//! - **Time and the reminder.** A round that judged or answered a group
//!   adds its time to today's in the record and to this run's count; when
//!   the count reaches `practice_session_minutes`, the reminder is said
//!   after the group's score or answer, never inside a group.
//! - **Five drills.** Koch practice draws from the characters of the
//!   learner's Koch lesson (`textweaver_cw::training`); random character
//!   practice from every character the course teaches; random word
//!   practice from common words and contact abbreviations; call sign
//!   practice makes up call signs from national prefixes, never from a
//!   list of people; practice from this document draws the words of plain
//!   letters and figures in the selection, or in the whole open document.
//! - **A copy round** is `practice_groups` groups of `practice_group`
//!   characters. For each group a prompt opens ("Group 2 of 10."), the
//!   group is sent, and the learner types what they heard and presses
//!   Enter. The score is said in words, count first ("9 of 10. Missed: K
//!   as R. Sent: ..."). Enter with nothing typed sends the group again;
//!   Escape stops. A Koch round at `practice_threshold` percent or more
//!   adds the next character. The group is never shown before the answer:
//!   not as dots and dashes (the owner's decision), not on the status
//!   line, and not by RSVP.
//! - **A sending round** shows the group on the prompt's line ("Send: K M
//!   R K M. Group 1 of 10.") in a prompt of its own purpose
//!   (`PromptPurpose::CwSend`, "Key what is shown"), which takes keyed
//!   text only: no Morse code answers, cancels or opens anything there. A
//!   turn ends by a rest of the key (`practice_send_pause_ms`) or by Enter
//!   on the keyboard; Escape stops. Practice turns CW keying on for the
//!   round when it is off, says the keys the first time in a session, and
//!   turns keying off again after; keying that was on stays on. Nothing
//!   keyed is dropped unjudged and unsaid: what reached the answer is
//!   judged, and what did not is spoken as not typed. A sending round
//!   never changes the Koch lesson.
//! - **No wait is silent or endless.** Practice's own engine gets 10
//!   seconds to start; a sending turn with nothing keyed is reminded once
//!   at 30 seconds and ends the round at 5 minutes; a round whose prompt is
//!   gone (another prompt, the command palette, or a list shown over it)
//!   ends at the next tick, and gives back keying it turned on.
//! - **Sending Morse code** ([`App::cw_sound`]): with CW as the speech
//!   engine and textweaver speaking its own messages, the text is queued
//!   after the message on that engine; otherwise it is timed to follow the
//!   message (on CW, or on a CW engine of practice's own, started on a
//!   helper thread with the frontend's speech starter): its expected
//!   length at the speech rate, plus `practice_delay_ms`.
//! - **The record of misses.** After each checked group, each character
//!   of the group gets an outcome, kept apart for copying and sending (the
//!   last 20 of each). Koch and random character groups favor the
//!   characters missed lately, up to four times as often
//!   (`practice_weighting`); with no miss on record the groups are the
//!   same as without weighting. The progress command names the characters
//!   missed most.
//! - **Progress** (the Koch lesson, the latest rounds and the record) is
//!   kept in `cw-practice.json` in the data folder
//!   ([`textweaver_store::cw_practice`]), written through the background
//!   writer when a round finishes, and when a round with a checked group is
//!   stopped. A file that does not parse is set aside, and that is said
//!   once; a failed save is said once.

use std::collections::BTreeMap;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};

use textweaver_cw::training::{
    self, CWA_ORDER, Check, KOCH_ORDER, Miss, Rng, WEIGHT_BASE, order_characters, order_lessons,
};
use textweaver_keymap::ActionId;
use textweaver_lexicon::args;
use textweaver_speech::{SayMode, SpeechService};
use textweaver_store::cw_practice::{CwPractice, Drill, Loaded, PracticeScore, WordSource};

use textweaver_store::{CwPracticeMode, CwPracticeModeChoice, CwPracticeOrder};

use crate::app::{App, Mode};
use crate::command::{Effect, PromptPurpose};
use crate::cw_source::{CwKeyState, QuietStart};

/// A round of this way is sounded in Morse code: copying, listening and
/// echo. Sending shows its group instead.
fn sounded(mode: CwPracticeModeChoice) -> bool {
    mode != CwPracticeModeChoice::Send
}

/// A round of this way is keyed back with CW keying: sending and echo.
fn keyed(mode: CwPracticeModeChoice) -> bool {
    matches!(
        mode,
        CwPracticeModeChoice::Send | CwPracticeModeChoice::Echo
    )
}

/// The prompt purposes of practice rounds, whatever the way.
pub(crate) fn practice_purpose(p: PromptPurpose) -> bool {
    matches!(
        p,
        PromptPurpose::CwCopy
            | PromptPurpose::CwSend
            | PromptPurpose::CwListen
            | PromptPurpose::CwEcho
    )
}

/// A row of progress or a status line longer than this is shortened or
/// left out: one line of a 40-cell Braille display.
const LINE_CELLS: usize = 40;

/// The character order practice uses now, from the settings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct OrderInUse {
    /// The order: the setting's, or Learn CW Online's when the learner's
    /// own has fewer than two characters.
    pub order: CwPracticeOrder,
    /// Its characters.
    pub chars: Vec<char>,
    /// The learner's own order left this many characters out.
    pub left_out: usize,
    /// The prosigns the learner's own order left out, by name (`<SK>`).
    pub prosigns: Vec<String>,
    /// The learner's own order was too short, so Learn CW Online's is used.
    pub fell_back: bool,
}

impl OrderInUse {
    /// The order's last lesson.
    pub fn lessons(&self) -> u8 {
        order_lessons(self.chars.len())
    }
}

/// The engine id of CW.
const CW: &str = textweaver_engines::cw::BACKEND_ID;

/// Added to the rest when the last tone typed nothing.
const SEND_GRACE_MS: f64 = 2000.0;
/// A blank answer and a silent key for this long is said once.
const SEND_HINT_AFTER_MS: f64 = 30_000.0;
/// A sending turn left alone this long ends the round.
const SEND_IDLE_LIMIT_MS: f64 = 300_000.0;
/// [`SEND_IDLE_LIMIT_MS`] in minutes, as said.
const SEND_IDLE_MINUTES: u32 = 5;
/// How long practice's own engine may take to start.
const ENGINE_START_LIMIT: Duration = Duration::from_secs(10);
/// The fewest and most words gathered from a document.
const DOCUMENT_WORDS_MIN: usize = 10;
const DOCUMENT_WORDS_MAX: usize = 20_000;
/// How many characters progress names for each way of practice.
const WEAK_SHOWN: usize = 3;

/// Practice state: the progress read from disk, the round under way, and
/// the CW engine practice started for itself.
#[derive(Default)]
pub(crate) struct CwPracticeState {
    /// `cw-practice.json`, read on first use.
    progress: Option<CwPractice>,
    /// The round under way.
    round: Option<Round>,
    /// The CW engine started for practice (when CW is not the speech
    /// engine).
    speech: Option<SpeechService>,
    /// That engine, while it starts on a helper thread.
    starting: Option<Receiver<Option<SpeechService>>>,
    /// The drill generator, seeded from the clock on first use.
    rng: Option<Rng>,
    /// Practice turned keying on for the round under way.
    owns_keying: bool,
    /// The tests' stand-in for keying.
    keying_stand_in: Option<PracticeKeying>,
    /// The first tick of the wait for practice's own engine.
    engine_wait_from: Option<Instant>,
    /// Owed to the next practice command that speaks.
    notice: Option<FileNotice>,
    /// The failed save was said this session.
    save_failure_said: bool,
    /// The file must not be written this session: it exists and could not
    /// be read or set aside. (False by default, so the derived default is
    /// a learner whose file may be written.)
    read_only: bool,
    /// The key names and speed were said this session.
    key_names_said: bool,
    /// Text waiting to be sent in Morse code, and when.
    sending: Option<(String, Instant)>,
    /// Seconds practiced in this run since the session reminder was last
    /// said (or since the start), rounds under way not included.
    run_seconds: f64,
    /// Tests: added to the practice clock.
    clock_offset: Duration,
    /// Tests: the local date in place of the computer's.
    date_stand_in: Option<String>,
    /// The code tree said what it is in this run.
    pub(crate) tree_map_said: bool,
}

impl std::fmt::Debug for CwPracticeState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CwPracticeState")
            .field("round", &self.round)
            .field("speech", &self.speech.is_some())
            .field("starting", &self.starting.is_some())
            .field("owns_keying", &self.owns_keying)
            .field("sending", &self.sending.is_some())
            .finish_non_exhaustive()
    }
}

/// A round of practice.
#[derive(Debug)]
struct Round {
    drill: Drill,
    /// The Koch lesson practiced (Koch rounds).
    lesson: u8,
    /// The character order in use when it started.
    order: OrderInUse,
    /// Copied, sent, listened to or echoed; kept whatever the setting
    /// becomes.
    mode: CwPracticeModeChoice,
    /// When it started, by the practice clock.
    started: Instant,
    /// A group was judged, or in listening answered: its time counts.
    counted: bool,
    /// Listening: when the group's answer is said.
    answer_at: Option<Instant>,
    /// Echo: keying is taken from this time, when the group has sounded.
    accept_at: Option<Instant>,
    /// For a word round, where the words come from.
    words: WordSource,
    /// The document's words (a document round).
    pool: Vec<String>,
    /// The group being copied or sent.
    group: String,
    /// Its number, from 1.
    n: u32,
    /// The groups in the round.
    groups: u32,
    correct: u32,
    total: u32,
    /// A group of this round was checked: the record is saved even when
    /// the round is stopped.
    checked: bool,
    /// The sending turn under way.
    turn: Option<SendTurn>,
}

impl Round {
    /// The purpose of the round's prompt.
    fn purpose(&self) -> PromptPurpose {
        match self.mode {
            CwPracticeModeChoice::Copy => PromptPurpose::CwCopy,
            CwPracticeModeChoice::Send => PromptPurpose::CwSend,
            CwPracticeModeChoice::Listen => PromptPurpose::CwListen,
            CwPracticeModeChoice::Echo => PromptPurpose::CwEcho,
        }
    }

    /// The way the record keeps the round; `None` for listening, which
    /// keeps no score.
    fn recorded(&self) -> Option<CwPracticeMode> {
        self.mode.recorded()
    }
}

/// True when a group of `drill` from `words` is written one character at
/// a time: characters and call signs. Words are written as words. The one
/// place this is decided.
fn spelled(drill: Drill, words: WordSource) -> bool {
    drill != Drill::Words || words == WordSource::Callsigns
}

/// One sending turn. Its times are `CwKeyState::now_ms`, the keying clock.
#[derive(Debug, Default)]
struct SendTurn {
    /// The first tick of the turn.
    opened_ms: Option<f64>,
    /// The answer at the last guarded tick, without white space at its end.
    seen: String,
    /// The guarded tick that last saw it differ.
    changed_ms: Option<f64>,
    /// "Nothing keyed yet" was said.
    hinted: bool,
    /// The guard did not hold at the last tick.
    away: bool,
}

impl SendTurn {
    /// A tick of the turn at `now`: the turn's start, when this is its
    /// first.
    fn begin(&mut self, now: f64) {
        self.opened_ms.get_or_insert(now);
    }

    /// A guarded tick at `now` read `answer`. After a tick away the answer
    /// is read afresh and the stillness starts again from this tick; the
    /// start of the turn stays where it was.
    fn see(&mut self, answer: &str, now: f64) {
        let seen = answer.trim_end();
        let was_away = std::mem::take(&mut self.away);
        if was_away || seen != self.seen {
            seen.clone_into(&mut self.seen);
            self.changed_ms = Some(now);
        }
    }
}

/// True when the key's rest ends the turn: every clause but the guard,
/// which the caller has passed, and the queue, which the caller reads.
/// Pure, so it is tested without an app.
fn send_turn_over(turn: &SendTurn, key: CwKeyState, answer: &str, pause_ms: f64) -> bool {
    if answer.trim().is_empty() || key.tone_on {
        return false;
    }
    let (Some(end), Some(opened)) = (key.last_tone_end_ms, turn.opened_ms) else {
        return false;
    };
    // A tone has ended since the turn began.
    if end < opened {
        return false;
    }
    let silent = key.now_ms - end;
    if silent < pause_ms {
        return false;
    }
    let still = key.now_ms - turn.changed_ms.unwrap_or(opened);
    if still < pause_ms {
        return false;
    }
    // The last tone typed something, or the grace has passed.
    turn.changed_ms.is_some_and(|c| c >= end) || silent >= pause_ms + SEND_GRACE_MS
}

/// How long the turn has been left alone: `key.now_ms` less the latest of
/// the turn's start, the last tone's end and, when `with_changes`, the
/// last change of the answer. Pure.
fn send_turn_idle_ms(turn: &SendTurn, key: CwKeyState, with_changes: bool) -> f64 {
    let Some(opened) = turn.opened_ms else {
        return 0.0;
    };
    let mut latest = opened;
    if let Some(end) = key.last_tone_end_ms {
        latest = latest.max(end);
    }
    if with_changes && let Some(c) = turn.changed_ms {
        latest = latest.max(c);
    }
    (key.now_ms - latest).max(0.0)
}

/// What reading the practice file left to be said.
#[derive(Clone, Debug, PartialEq, Eq)]
enum FileNotice {
    /// The file did not parse; it was set aside under this name.
    SetAside(String),
    /// The file could not be read; the error.
    Unreadable(String),
}

/// How a round ends before its last group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Closing {
    /// Escape: "Practice stopped."
    Stopped,
    /// Its prompt is gone, or a list took its model.
    PromptClosed,
    /// A sending turn was left alone.
    Idle,
    /// Keying went off under a sending round.
    KeyingLost,
    /// Practice's engine did not start.
    Unavailable,
    /// A new round starts over it; nothing is said. The new round is keyed
    /// (it keeps keying this practice turned on) and sounded (it keeps
    /// practice's engine).
    Replaced { keyed: bool, sounded: bool },
}

/// What a tick of a sending round does.
enum SendStep {
    Nothing,
    Hint,
    End(String),
    Close(Closing),
}

/// Tests: practice's view of keying, in place of the real one.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PracticeKeying {
    /// What the quiet start answers.
    pub start: QuietStart,
    /// What `cw_key_state` answers.
    pub state: Option<CwKeyState>,
    /// How often practice asked for a quiet stop.
    pub stops: u32,
}

/// Roughly how long `text` takes to say at `wpm` words per minute (six
/// characters to a word).
fn speaking_time(text: &str, wpm: u16) -> Duration {
    let chars = u64::try_from(text.chars().count()).unwrap_or(u64::MAX);
    let wpm = u64::from(wpm.max(1));
    Duration::from_millis(chars.saturating_mul(10_000) / wpm)
}

/// The characters most missed in `mode`: up to [`WEAK_SHOWN`] with any
/// miss on record, heaviest first, ties in the order in use, then any
/// character of the record outside it.
fn weakest(p: &CwPractice, mode: CwPracticeMode, order: &[char]) -> Vec<char> {
    let mut all: Vec<char> = order.to_vec();
    for key in p.characters.keys() {
        let mut cs = key.chars();
        if let (Some(c), None) = (cs.next(), cs.next())
            && !all.contains(&c)
        {
            all.push(c);
        }
    }
    let mut weak: Vec<(char, u32)> = all
        .iter()
        .filter_map(|&c| {
            let (asked, missed) = p.character_counts(c, mode);
            (missed > 0).then(|| (c, training::miss_weight(asked, missed)))
        })
        .collect();
    // Stable, so equal weights keep the order.
    weak.sort_by_key(|&(_, w)| std::cmp::Reverse(w));
    weak.into_iter().take(WEAK_SHOWN).map(|(c, _)| c).collect()
}

/// `items` joined by ", " into `id`'s `$chars`, as many as keep the line
/// within [`LINE_CELLS`]; `None` when not even one fits. `make` renders
/// the line for a list of names.
fn fitting_list(names: &[String], make: &dyn Fn(&str) -> String) -> Option<String> {
    let mut best = None;
    for n in 1..=names.len() {
        let line = make(&names[..n].join(", "));
        if line.chars().count() > LINE_CELLS {
            break;
        }
        best = Some(line);
    }
    best
}

/// The answer of a listening group as the status line shows it: "Answer:
/// K M R U.", cut at a character boundary to fit [`LINE_CELLS`] with "and
/// more" when it is long (it is said whole). `make(names, more)` renders
/// the line.
fn listen_answer_line(names: &[String], make: &dyn Fn(&str, bool) -> String) -> String {
    let all = make(&names.join(" "), false);
    if all.chars().count() <= LINE_CELLS {
        return all;
    }
    let mut best = make("", true);
    for n in 1..names.len() {
        let line = make(&names[..n].join(" "), true);
        if line.chars().count() > LINE_CELLS {
            break;
        }
        best = line;
    }
    best
}

/// The one confusion a judged group shows, if it shows one: the answer has
/// as many characters as the group (white space aside) and exactly one
/// miss, a character answered as another. A swap ("MK" for "KM") is two
/// misses and shows none.
fn confusion_pair(group: &str, answer: &str, check: &Check) -> Option<(char, char)> {
    let len = |s: &str| s.chars().filter(|c| !c.is_whitespace()).count();
    if len(group) != len(answer) {
        return None;
    }
    match check.misses.as_slice() {
        [Miss::Wrong { sent, typed }] => Some((*sent, *typed)),
        _ => None,
    }
}

/// The sentence naming an order, or `None` for Learn CW Online's, the
/// default, which is not named.
fn order_id(order: CwPracticeOrder) -> Option<&'static str> {
    match order {
        CwPracticeOrder::Lcwo => None,
        CwPracticeOrder::Cwa => Some("cw-practice-order-cwa"),
        CwPracticeOrder::Custom => Some("cw-practice-order-custom"),
    }
}

/// `first` and `then`, as one thing said.
fn join_said(first: Option<String>, then: String) -> String {
    match first {
        Some(f) => format!("{f} {then}"),
        None => then,
    }
}

impl App {
    /// The practice commands.
    pub(crate) fn cw_practice_action(&mut self, a: ActionId) -> Vec<Effect> {
        match a {
            ActionId::CwPracticeKoch => self.start_cw_practice(Drill::Koch, WordSource::List),
            ActionId::CwPracticeCharacters => {
                self.start_cw_practice(Drill::Characters, WordSource::List)
            }
            ActionId::CwPracticeWords => self.start_cw_practice(Drill::Words, WordSource::List),
            ActionId::CwPracticeCallsigns => {
                self.start_cw_practice(Drill::Words, WordSource::Callsigns)
            }
            ActionId::CwPracticeDocument => {
                self.start_cw_practice(Drill::Words, WordSource::Document)
            }
            ActionId::CwPracticeMode => self.cw_practice_mode_switch(),
            ActionId::CwPracticeLesson => self.cw_lesson_prompt(),
            ActionId::CwPracticeProgress => self.cw_practice_progress_list(),
            _ => vec![Effect::Redraw],
        }
    }

    /// The practice clock: now, plus what a test moved it on by.
    fn practice_now(&self) -> Instant {
        Instant::now() + self.cw_practice.clock_offset
    }

    /// Tests: moves the practice clock on by `by`, as if that much time
    /// had passed inside the round under way.
    #[doc(hidden)]
    pub fn advance_cw_practice_clock(&mut self, by: Duration) {
        self.cw_practice.clock_offset += by;
    }

    /// Tests: the local date practice dates its time by, in place of the
    /// computer's; `None` gives the computer's back.
    #[doc(hidden)]
    pub fn set_cw_practice_date(&mut self, date: Option<&str>) {
        self.cw_practice.date_stand_in = date.map(str::to_owned);
    }

    /// The local date, `YYYY-MM-DD`, from the computer's clock and time
    /// zone (or the tests' stand-in).
    fn practice_date(&self) -> String {
        self.cw_practice
            .date_stand_in
            .clone()
            .unwrap_or_else(crate::templates::local_date)
    }

    /// The character order practice uses now.
    pub(crate) fn practice_order(&self) -> OrderInUse {
        let cw = &self.settings.speech.cw;
        let lcwo = |fell_back| OrderInUse {
            order: CwPracticeOrder::Lcwo,
            chars: KOCH_ORDER.to_vec(),
            left_out: 0,
            prosigns: Vec::new(),
            fell_back,
        };
        match cw.practice_order {
            CwPracticeOrder::Lcwo => lcwo(false),
            CwPracticeOrder::Cwa => OrderInUse {
                order: CwPracticeOrder::Cwa,
                chars: CWA_ORDER.to_vec(),
                left_out: 0,
                prosigns: Vec::new(),
                fell_back: false,
            },
            CwPracticeOrder::Custom => {
                let own = training::parse_order(&cw.practice_order_custom);
                if own.chars.len() < 2 {
                    lcwo(true)
                } else {
                    OrderInUse {
                        order: CwPracticeOrder::Custom,
                        chars: own.chars,
                        left_out: own.left_out,
                        prosigns: own.prosigns,
                        fell_back: false,
                    }
                }
            }
        }
    }

    /// The Koch lesson of `order`, capped to its last lesson (a learner's
    /// own order that got shorter keeps its number, capped).
    fn practice_lesson_in(&mut self, order: &OrderInUse) -> u8 {
        let top = order.lessons();
        self.practice_progress().lesson(order.order).clamp(1, top)
    }

    /// The Koch lesson reached in the character order in use, and that
    /// lesson's characters: the code tree's lesson view.
    pub(crate) fn cw_lesson_characters(&mut self) -> (u8, Vec<char>) {
        let order = self.practice_order();
        let lesson = self.practice_lesson_in(&order);
        (lesson, order_characters(&order.chars, lesson).to_vec())
    }

    /// The order's sentence when it is not Learn CW Online's, and what the
    /// learner's own order left out or could not do: said when a round
    /// that draws from the order starts.
    fn order_sentences(&self, order: &OrderInUse) -> Vec<String> {
        let mut out = Vec::new();
        if order.fell_back {
            out.push(self.msg("cw-practice-order-fallback"));
        }
        if order.left_out > 0 {
            out.push(self.msg_args(
                "cw-practice-order-dropped",
                &args!["count" => order.left_out],
            ));
        }
        if !order.prosigns.is_empty() {
            out.push(self.msg_args(
                "cw-practice-order-prosigns",
                &args![
                    "names" => order.prosigns.join(", "),
                    "count" => order.prosigns.len()
                ],
            ));
        }
        if let Some(id) = order_id(order.order) {
            out.push(self.msg(id));
        }
        out
    }

    /// Gives practice a CW engine of its own, instead of starting one with
    /// the frontend's speech starter: tests pass one on the null audio
    /// output.
    #[doc(hidden)]
    pub fn set_cw_practice_speech(&mut self, speech: SpeechService) {
        self.cw_practice.speech = Some(speech);
    }

    /// Tests: practice waits on `rx` for its engine, as it waits on the
    /// helper thread that runs the frontend's speech starter. The test
    /// answers, or drops the sender to end the wait without a word.
    #[doc(hidden)]
    pub fn set_cw_practice_starting(&mut self, rx: Receiver<Option<SpeechService>>) {
        self.cw_practice.starting = Some(rx);
        self.cw_practice.engine_wait_from = None;
    }

    /// Tests: while set, practice calls none of the three keying entry
    /// points (the quiet start, the quiet stop, the key's state) and reads
    /// this value in their place. Everything else is real.
    #[doc(hidden)]
    pub fn set_cw_practice_keying(&mut self, keying: Option<PracticeKeying>) {
        self.cw_practice.keying_stand_in = keying;
    }

    /// Tests: the stand-in as it stands, with its count of stops.
    #[doc(hidden)]
    pub fn cw_practice_keying(&self) -> Option<PracticeKeying> {
        self.cw_practice.keying_stand_in
    }

    /// For tests: [`cw_practice_running`](Self::cw_practice_running), seen
    /// from outside the crate (a round put away by a sync arrival).
    #[doc(hidden)]
    pub fn cw_practice_in_round(&self) -> bool {
        self.cw_practice_running()
    }

    /// True while a round is under way, copy or sending, a sending round
    /// that stands still included. The code tree opens only while this is
    /// false, and never releases practice's engine while it is true.
    pub(crate) fn cw_practice_running(&self) -> bool {
        self.cw_practice.round.is_some()
    }

    /// The Koch lesson reached in the character order in use, from
    /// `cw-practice.json`. Says nothing, not even about a damaged file:
    /// that is left to the next practice command that speaks.
    pub fn cw_koch_lesson(&mut self) -> u8 {
        let order = self.practice_order();
        self.practice_lesson_in(&order)
    }

    /// The progress, read on first use. A file that does not parse is set
    /// aside; one that exists and cannot be read is not written this
    /// session. Either is noted, to be said by the next practice command
    /// that speaks; nothing is said here.
    fn practice_progress(&mut self) -> &mut CwPractice {
        if self.cw_practice.progress.is_none() {
            let loaded = match self.paths.as_ref() {
                Some(p) => CwPractice::load_checked(p),
                None => Loaded::Read(CwPractice::default()),
            };
            let progress = match loaded {
                Loaded::Read(p) => p,
                Loaded::SetAside(path) => {
                    let file = path
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    log::warn!("CW practice progress did not parse; set aside as {file}");
                    self.cw_practice.notice = Some(FileNotice::SetAside(file));
                    CwPractice::default()
                }
                Loaded::Unreadable(e) => {
                    log::warn!("cannot read CW practice progress: {e}");
                    self.cw_practice.notice = Some(FileNotice::Unreadable(e));
                    self.cw_practice.read_only = true;
                    CwPractice::default()
                }
            };
            self.cw_practice.progress = Some(progress);
        }
        self.cw_practice
            .progress
            .get_or_insert_with(CwPractice::default)
    }

    /// What reading the file left to be said, once: the first sentence of
    /// the practice command that says it.
    fn take_practice_notice(&mut self) -> Option<String> {
        self.practice_progress();
        Some(match self.cw_practice.notice.take()? {
            FileNotice::SetAside(file) => {
                self.msg_args("cw-practice-set-aside", &args!["file" => file])
            }
            FileNotice::Unreadable(error) => {
                self.msg_args("cw-practice-read-failed", &args!["error" => error])
            }
        })
    }

    /// The rows of practice progress, each one fact within 40 characters
    /// that starts with what it is about, each left out when it has
    /// nothing to say: the lesson, the order (not for the default), the
    /// mode, the latest scores copying and sending, the characters missed
    /// most, the confusions, and today's time. With no record at all, one
    /// row says so.
    pub(crate) fn cw_practice_progress_rows(&mut self) -> Vec<String> {
        let order = self.practice_order();
        let lesson = self.practice_lesson_in(&order);
        let p = self.practice_progress().clone();
        if p.is_fresh() {
            return vec![self.msg("cw-progress-none")];
        }
        let mut rows = Vec::new();
        rows.push(self.msg_args(
            "cw-progress-lesson",
            &args!["lesson" => lesson, "total" => order.lessons()],
        ));
        // The newest character on a row of its own: the longest name in
        // any language still fits 40 characters there.
        if let Some(&c) = order_characters(&order.chars, lesson).last() {
            let new = self.char_name(c);
            rows.push(self.msg_args("cw-progress-newest", &args!["new" => new]));
        }
        if let Some(id) = order_id(order.order) {
            rows.push(self.msg(id));
        }
        rows.push(self.msg(match self.settings.speech.cw.practice_mode {
            CwPracticeModeChoice::Copy => "cw-progress-mode-copy",
            CwPracticeModeChoice::Send => "cw-progress-mode-send",
            CwPracticeModeChoice::Listen => "cw-progress-mode-listen",
            CwPracticeModeChoice::Echo => "cw-progress-mode-echo",
        }));
        for (mode, id) in [
            (CwPracticeMode::Copy, "cw-progress-copy"),
            (CwPracticeMode::Send, "cw-progress-send"),
        ] {
            let mut scores: Vec<String> = p
                .recent
                .iter()
                .rev()
                .filter(|s| s.mode == mode)
                .take(3)
                .map(|s| training::percent(s.correct, s.total).to_string())
                .collect();
            if scores.is_empty() {
                continue;
            }
            // Newest last.
            scores.reverse();
            rows.push(self.msg_args(id, &args!["scores" => scores.join(", ")]));
        }
        for (mode, id) in [
            (CwPracticeMode::Copy, "cw-progress-missed-copy"),
            (CwPracticeMode::Send, "cw-progress-missed-send"),
        ] {
            let weak = weakest(&p, mode, &order.chars);
            let names: Vec<String> = weak.iter().map(|&c| self.char_name(c)).collect();
            let make = |chars: &str| self.msg_args(id, &args!["chars" => chars]);
            // When not even one name fits the line, the characters
            // themselves do, so the row is never lost.
            let bare: Vec<String> = weak.iter().map(char::to_string).collect();
            rows.extend(fitting_list(&names, &make).or_else(|| fitting_list(&bare, &make)));
        }
        for (mode, id, short) in [
            (
                CwPracticeMode::Copy,
                "cw-progress-confused-copy",
                "cw-progress-confused-copy-short",
            ),
            (
                CwPracticeMode::Send,
                "cw-progress-confused-send",
                "cw-progress-confused-send-short",
            ),
        ] {
            for (sent_c, answered_c, count) in p.confusion_counts(mode).into_iter().take(WEAK_SHOWN)
            {
                let (sent, answered) = (self.char_name(sent_c), self.char_name(answered_c));
                let full = self.msg_args(
                    id,
                    &args!["sent" => sent.as_str(), "answered" => answered.as_str(), "count" => count],
                );
                let named = self.msg_args(
                    short,
                    &args!["sent" => sent.as_str(), "answered" => answered.as_str()],
                );
                // Two long names: the characters themselves, so the row is
                // never lost.
                let bare = self.msg_args(
                    short,
                    &args!["sent" => sent_c.to_string(), "answered" => answered_c.to_string()],
                );
                let shown = [full, named]
                    .into_iter()
                    .find(|r| r.chars().count() <= LINE_CELLS)
                    .unwrap_or(bare);
                rows.push(shown);
            }
        }
        let seconds = p.time_on(&self.practice_date());
        if seconds > 0 {
            let minutes = seconds.div_ceil(60);
            rows.push(self.msg_args("cw-progress-today", &args!["minutes" => minutes]));
        }
        rows
    }

    /// The command "Practice progress": the rows as a list that opens on
    /// row 1. A notice owed about the file is row 1, so opening the list
    /// cannot cut it off. Escape closes it.
    fn cw_practice_progress_list(&mut self) -> Vec<Effect> {
        let notice = self.take_practice_notice();
        let mut items: Vec<String> = notice.into_iter().collect();
        items.extend(self.cw_practice_progress_rows());
        let title = self.msg("name-cw-practice-progress");
        self.list = Some(crate::app::ListKind::Info);
        vec![Effect::ShowList { title, items }]
    }

    /// The command "Practice mode": steps through the four ways in the
    /// order copy, send, listen, echo, and says the new one. No engine
    /// reads the setting, so none is told.
    fn cw_practice_mode_switch(&mut self) -> Vec<Effect> {
        let cw = &mut self.settings.speech.cw;
        let (next, id) = match cw.practice_mode {
            CwPracticeModeChoice::Copy => (CwPracticeModeChoice::Send, "cw-practice-mode-send"),
            CwPracticeModeChoice::Send => (CwPracticeModeChoice::Listen, "cw-practice-mode-listen"),
            CwPracticeModeChoice::Listen => (CwPracticeModeChoice::Echo, "cw-practice-mode-echo"),
            CwPracticeModeChoice::Echo => (CwPracticeModeChoice::Copy, "cw-practice-mode-copy"),
        };
        cw.practice_mode = next;
        self.settings_dirty = true;
        let msg = self.msg(id);
        self.tell(&msg);
        vec![Effect::Redraw]
    }

    /// The command "Choose the Koch lesson": asks for a lesson of the
    /// order in use, with the current one as the starting text. Refused
    /// during a round.
    fn cw_lesson_prompt(&mut self) -> Vec<Effect> {
        if self.cw_practice_running() {
            let msg = self.msg("cw-tree-practice-running");
            self.tell(&msg);
            return vec![Effect::Redraw];
        }
        let notice = self.take_practice_notice();
        let order = self.practice_order();
        let lesson = self.practice_lesson_in(&order);
        let label = self.msg_args("cw-practice-lesson-ask", &args!["total" => order.lessons()]);
        // A learner's own order too short to use: said first, as a Koch
        // round says it, so the lesson set is known to be Learn CW
        // Online's.
        let mut first: Vec<String> = notice.into_iter().collect();
        if order.fell_back {
            first.push(self.msg("cw-practice-order-fallback"));
        }
        let first = (!first.is_empty()).then(|| first.join(" "));
        let said = join_said(first, label.clone());
        if !self.mode.is_prompt() {
            self.return_mode = self.mode;
        }
        self.mode = Mode::for_prompt(PromptPurpose::CwLesson);
        self.prompt_purpose = PromptPurpose::CwLesson;
        self.pending_prompt_text = Some(lesson.to_string());
        self.tell(&said);
        vec![Effect::Prompt {
            label,
            purpose: PromptPurpose::CwLesson,
        }]
    }

    /// The lesson prompt's answer: a whole number from 1 to the order's
    /// last lesson sets it and says the lesson; anything else says the
    /// range and asks again. Nothing else changes.
    pub(crate) fn answer_cw_lesson(&mut self, text: &str) -> Vec<Effect> {
        if self.cw_practice_running() {
            let msg = self.msg("cw-tree-practice-running");
            self.tell(&msg);
            return vec![Effect::Redraw];
        }
        let order = self.practice_order();
        let top = order.lessons();
        let Some(lesson) = text
            .trim()
            .parse::<u8>()
            .ok()
            .filter(|l| (1..=top).contains(l))
        else {
            let msg = self.msg_args("cw-practice-lesson-invalid", &args!["total" => top]);
            let label = self.msg_args("cw-practice-lesson-ask", &args!["total" => top]);
            if !self.mode.is_prompt() {
                self.return_mode = self.mode;
            }
            self.mode = Mode::for_prompt(PromptPurpose::CwLesson);
            self.prompt_purpose = PromptPurpose::CwLesson;
            self.pending_prompt_text = Some(text.trim().to_owned());
            self.tell(&msg);
            return vec![Effect::Prompt {
                label,
                purpose: PromptPurpose::CwLesson,
            }];
        };
        self.practice_progress().set_lesson(order.order, lesson);
        self.save_practice_progress();
        let chars = order_characters(&order.chars, lesson);
        let new = chars.last().map(|&c| self.char_name(c)).unwrap_or_default();
        let msg = self.msg_args(
            "cw-practice-lesson-set",
            &args!["lesson" => lesson, "total" => top, "count" => chars.len(), "new" => new],
        );
        self.tell(&msg);
        vec![Effect::Redraw]
    }

    /// The drill generator: every draw of every drill comes from it.
    fn practice_rng(&mut self) -> &mut Rng {
        self.cw_practice.rng.get_or_insert_with(|| {
            let seed = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos() as u64);
            Rng::new(seed)
        })
    }

    /// Seeds the drill generator, so a test knows the groups.
    #[doc(hidden)]
    pub fn seed_cw_practice(&mut self, seed: u64) {
        self.cw_practice.rng = Some(Rng::new(seed));
    }

    /// The weight of each character of `order` in `mode`, from the record
    /// (the record of misses is per character, whatever the order); empty
    /// (every weight [`WEIGHT_BASE`]) with weighting off. Listening has no
    /// record and is drawn as copying is.
    fn practice_weights(&mut self, mode: CwPracticeMode, order: &[char]) -> BTreeMap<char, u32> {
        if !self.settings.speech.cw.practice_weighting {
            return BTreeMap::new();
        }
        let p = self.practice_progress();
        order
            .iter()
            .map(|&c| {
                let (asked, missed) = p.character_counts(c, mode);
                (c, training::miss_weight(asked, missed))
            })
            .collect()
    }

    /// A new group for the round under way, from the order it started
    /// with. The weights are copied out of the progress before the
    /// generator is borrowed. At group size 1, Koch and random character
    /// groups are one character and word groups one word; call signs do
    /// not follow the size.
    fn draw_group(&mut self) -> String {
        let Some(r) = self.cw_practice.round.as_mut() else {
            return String::new();
        };
        let (drill, lesson, words) = (r.drill, r.lesson, r.words);
        let mode = r.recorded().unwrap_or(CwPracticeMode::Copy);
        let chars = r.order.chars.clone();
        let pool = std::mem::take(&mut r.pool);
        let size = usize::from(self.settings.speech.cw.practice_group);
        let weights = match drill {
            Drill::Koch | Drill::Characters => self.practice_weights(mode, &chars),
            Drill::Words => BTreeMap::new(),
        };
        let weight = |c: char| weights.get(&c).copied().unwrap_or(WEIGHT_BASE);
        let rng = self.practice_rng();
        let group = match (drill, words) {
            (Drill::Koch, _) => training::order_group_weighted(&chars, lesson, size, &weight, rng),
            (Drill::Characters, _) => {
                training::character_group_weighted_from(&chars, size, &weight, rng)
            }
            (Drill::Words, WordSource::List) => training::word_group(size, rng),
            (Drill::Words, WordSource::Callsigns) => training::callsign(rng),
            (Drill::Words, WordSource::Document) => training::word_group_from(&pool, size, rng),
        };
        if let Some(r) = self.cw_practice.round.as_mut() {
            r.pool = pool;
        }
        group
    }

    /// The words of the open document for practice, and whether they are
    /// the selection's. In edit mode the editor's text and selection,
    /// unsaved changes included; else the session's. `None` with no
    /// document open.
    fn practice_document_words(&self) -> Option<(Vec<String>, bool)> {
        if let Some(ed) = self.edit.as_ref().and_then(|e| e.session.editor()) {
            let text = ed.text();
            let sel = ed.selection();
            let (a, h) = (sel.anchor.0, sel.head.0);
            if a != h {
                let len = text.len_chars();
                let (start, end) = (a.min(h).min(len), a.max(h).min(len));
                let words =
                    training::practice_words(text.slice(start..end).chars(), DOCUMENT_WORDS_MAX);
                return Some((words, true));
            }
            let words = training::practice_words(text.chars(), DOCUMENT_WORDS_MAX);
            return Some((words, false));
        }
        let s = self.session.as_ref()?;
        if let Some(sel) = s.selection.filter(|r| !r.is_empty()) {
            let text = s.doc.slice(sel.clamp_to(s.doc.len_chars()));
            return Some((
                training::practice_words(text.chars(), DOCUMENT_WORDS_MAX),
                true,
            ));
        }
        Some((
            training::practice_words(s.doc.text().chars(), DOCUMENT_WORDS_MAX),
            false,
        ))
    }

    /// Starts a round: ends one under way, says what it practices, and
    /// opens the first group.
    fn start_cw_practice(&mut self, drill: Drill, words: WordSource) -> Vec<Effect> {
        let mode = self.settings.speech.cw.practice_mode;
        let notice = self.take_practice_notice();
        // Listening and echo need a voice that is not Morse code: with CW
        // as the speech engine, the group, the answer (and in echo the
        // sidetone and the score) would share one queue of tones.
        if matches!(
            mode,
            CwPracticeModeChoice::Listen | CwPracticeModeChoice::Echo
        ) && self.speech.backend_id() == CW
        {
            let id = if mode == CwPracticeModeChoice::Listen {
                "cw-practice-listen-refused"
            } else {
                "cw-practice-echo-refused"
            };
            let msg = join_said(notice, self.msg(id));
            self.error(&msg);
            return vec![Effect::Redraw];
        }
        // A document round needs words; with too few nothing changes.
        let (mut pool, mut selection) = (Vec::new(), false);
        if words == WordSource::Document {
            match self.practice_document_words() {
                None => {
                    let msg = join_said(notice, self.msg("cw-practice-no-document"));
                    self.tell(&msg);
                    return vec![Effect::Redraw];
                }
                Some((found, _)) if found.len() < DOCUMENT_WORDS_MIN => {
                    let few = self.msg_args(
                        "cw-practice-few-words",
                        &args!["count" => found.len(), "needed" => DOCUMENT_WORDS_MIN],
                    );
                    let msg = join_said(notice, few);
                    self.tell(&msg);
                    return vec![Effect::Redraw];
                }
                Some((found, sel)) => (pool, selection) = (found, sel),
            }
        }
        // Keying this practice turned on is carried into a keyed round.
        let carried =
            keyed(mode) && self.cw_practice.owns_keying && self.practice_key_state().is_some();
        if self.cw_practice_running() {
            self.end_round(
                Closing::Replaced {
                    keyed: keyed(mode),
                    sounded: sounded(mode),
                },
                None,
            );
        }
        if !carried {
            self.cw_practice.owns_keying = false;
        }
        self.stop_speech();
        self.stop_practice_sending();
        let mut parts: Vec<String> = notice.into_iter().collect();
        if sounded(mode) && !self.practice_engine_ready(&parts) {
            return vec![Effect::Redraw];
        }
        if keyed(mode) {
            let echo = mode == CwPracticeModeChoice::Echo;
            parts.push(self.msg(if echo {
                "cw-practice-echo"
            } else {
                "cw-practice-sending"
            }));
            {
                if !carried {
                    match self.practice_keying_start() {
                        QuietStart::Started => {
                            self.cw_practice.owns_keying = true;
                            if echo {
                                // One sentence: "Echo practice: CW keying
                                // on for this round."
                                parts.pop();
                                parts.push(self.msg("cw-practice-echo-keying-on"));
                            } else {
                                parts.push(self.msg("cw-practice-keying-on"));
                            }
                            if !std::mem::replace(&mut self.cw_practice.key_names_said, true) {
                                let how = self.cw_keying_how();
                                if !how.is_empty() {
                                    parts.push(how);
                                }
                            }
                        }
                        QuietStart::AlreadyOn => {}
                        QuietStart::Failed => {
                            // The keying file said why; the notice owed
                            // comes first.
                            parts.pop();
                            if !parts.is_empty() {
                                self.tell(&parts.join(" "));
                            }
                            self.close_orphan_practice_prompt();
                            let msg = self.msg("cw-practice-no-keying");
                            self.error(&msg);
                            return vec![Effect::Redraw];
                        }
                    }
                }
            }
        }
        let order = self.practice_order();
        let lesson = self.practice_lesson_in(&order);
        let groups = u32::from(self.settings.speech.cw.practice_groups.max(1));
        if mode == CwPracticeModeChoice::Listen {
            parts.push(self.msg("cw-practice-listen-start"));
        }
        if drill != Drill::Words {
            parts.extend(self.order_sentences(&order));
        }
        parts.push(self.practice_intro(drill, words, selection, lesson, groups, &order));
        self.cw_practice.round = Some(Round {
            drill,
            lesson,
            order,
            mode,
            started: self.practice_now(),
            counted: false,
            answer_at: None,
            accept_at: None,
            words,
            pool,
            group: String::new(),
            n: 1,
            groups,
            correct: 0,
            total: 0,
            checked: false,
            turn: None,
        });
        let group = self.draw_group();
        if let Some(r) = self.cw_practice.round.as_mut() {
            r.group = group;
        }
        let before = parts.join(" ");
        self.open_practice_prompt(&before, false)
    }

    /// Opens the round's prompt for its group, as its way does it.
    fn open_practice_prompt(&mut self, before: &str, again: bool) -> Vec<Effect> {
        match self.cw_practice.round.as_ref().map(|r| r.mode) {
            Some(CwPracticeModeChoice::Copy) => self.open_copy_prompt(before, again),
            Some(CwPracticeModeChoice::Send) => self.open_send_prompt(before, again),
            Some(CwPracticeModeChoice::Listen) => self.open_listen_prompt(before, again),
            Some(CwPracticeModeChoice::Echo) => self.open_echo_prompt(before, again),
            None => vec![Effect::Redraw],
        }
    }

    /// A sounded round needs a CW engine: CW as the speech engine, or
    /// practice's own, started here when there is none. False, with the
    /// error said after `parts`, when there is none and none can start.
    fn practice_engine_ready(&mut self, parts: &[String]) -> bool {
        if self.speech.backend_id() == CW || self.cw_practice.speech.is_some() {
            return true;
        }
        self.start_practice_engine();
        if self.cw_practice.starting.is_some() {
            return true;
        }
        // No CW engine and no way to start one.
        if !parts.is_empty() {
            self.tell(&parts.join(" "));
        }
        self.close_orphan_practice_prompt();
        let msg = self.msg("cw-practice-unavailable");
        self.error(&msg);
        false
    }

    /// A start failed after the old round was replaced, and that round
    /// left its prompt open (a replaced round does not close it): closes
    /// a practice prompt no round owns, so no keyed text goes into a
    /// prompt no one shows or judges.
    fn close_orphan_practice_prompt(&mut self) {
        if self.mode.is_prompt() && practice_purpose(self.prompt_purpose) {
            self.leave_prompt();
        }
        if self
            .prompt_model()
            .is_some_and(|p| practice_purpose(p.purpose))
        {
            self.prompt_model = None;
        }
    }

    /// What a round practices, said at its start.
    fn practice_intro(
        &self,
        drill: Drill,
        words: WordSource,
        selection: bool,
        lesson: u8,
        groups: u32,
        order: &OrderInUse,
    ) -> String {
        match (drill, words) {
            (Drill::Koch, _) => {
                let chars = order_characters(&order.chars, lesson);
                let new = chars.last().map(|&c| self.char_name(c)).unwrap_or_default();
                self.msg_args(
                    "cw-practice-koch-start",
                    &args![
                        "lesson" => lesson,
                        "total" => order.lessons(),
                        "count" => chars.len(),
                        "new" => new
                    ],
                )
            }
            (Drill::Characters, _) => {
                self.msg_args("cw-practice-characters-start", &args!["groups" => groups])
            }
            (Drill::Words, WordSource::List) => {
                self.msg_args("cw-practice-words-start", &args!["groups" => groups])
            }
            (Drill::Words, WordSource::Callsigns) => {
                self.msg_args("cw-practice-callsigns-start", &args!["groups" => groups])
            }
            (Drill::Words, WordSource::Document) => self.msg_args(
                if selection {
                    "cw-practice-selection-start"
                } else {
                    "cw-practice-document-start"
                },
                &args!["groups" => groups],
            ),
        }
    }

    /// Starts a CW engine for practice on a helper thread, with the
    /// frontend's speech starter; [`App::cw_practice_tick`] picks it up,
    /// or gives up on it after [`ENGINE_START_LIMIT`].
    pub(crate) fn start_practice_engine(&mut self) {
        if self.cw_practice.starting.is_some() {
            return;
        }
        let Some(starter) = self.speech_starter() else {
            return;
        };
        let mut settings = self.settings.clone();
        settings.speech.backend = CW.to_owned();
        let (tx, rx) = std::sync::mpsc::channel();
        let wake = self.waker_slot();
        let spawned = std::thread::Builder::new()
            .name("textweaver-cw-practice".into())
            .spawn(move || {
                let (service, id, _) = starter(&settings);
                let _ = tx.send((id == CW).then_some(service));
                wake.wake();
            });
        if spawned.is_ok() {
            self.cw_practice.starting = Some(rx);
            self.cw_practice.engine_wait_from = None;
        }
    }

    /// Opens the copy prompt for the round's group, saying `before` first
    /// (what the round practices, or the last group's score); `again`
    /// says the group is sent again. Then sends the group.
    fn open_copy_prompt(&mut self, before: &str, again: bool) -> Vec<Effect> {
        let Some(round) = self.cw_practice.round.as_ref() else {
            return vec![Effect::Redraw];
        };
        let (n, groups, group) = (round.n, round.groups, round.group.clone());
        let id = if again {
            "cw-practice-again"
        } else {
            "cw-practice-group"
        };
        let label = self.msg_args(id, &args!["n" => n, "groups" => groups]);
        let said = join_said(
            (!before.is_empty()).then(|| before.to_owned()),
            label.clone(),
        );
        if !self.mode.is_prompt() {
            self.return_mode = self.mode;
        }
        self.mode = Mode::for_prompt(PromptPurpose::CwCopy);
        self.prompt_purpose = PromptPurpose::CwCopy;
        self.tell(&said);
        self.cw_sound(&group, &said);
        vec![Effect::Prompt {
            label,
            purpose: PromptPurpose::CwCopy,
        }]
    }

    /// Opens the sending prompt for the round's group, saying `before`
    /// first; `again` says the group again. The prompt's label is the
    /// group to send; nothing is sent in Morse code.
    fn open_send_prompt(&mut self, before: &str, again: bool) -> Vec<Effect> {
        let Some(round) = self.cw_practice.round.as_mut() else {
            return vec![Effect::Redraw];
        };
        round.turn = Some(SendTurn::default());
        let (n, groups) = (round.n, round.groups);
        let spell = spelled(round.drill, round.words);
        let group = round.group.clone();
        let text = self.written(&group, spell);
        let label = self.msg_args(
            "cw-practice-send",
            &args!["text" => text.clone(), "n" => n, "groups" => groups],
        );
        let this = if again {
            self.msg_args(
                "cw-practice-send-again",
                &args!["text" => text, "n" => n, "groups" => groups],
            )
        } else {
            label.clone()
        };
        let said = join_said((!before.is_empty()).then(|| before.to_owned()), this);
        if !self.mode.is_prompt() {
            self.return_mode = self.mode;
        }
        self.mode = Mode::for_prompt(PromptPurpose::CwSend);
        self.prompt_purpose = PromptPurpose::CwSend;
        self.tell(&said);
        vec![Effect::Prompt {
            label,
            purpose: PromptPurpose::CwSend,
        }]
    }

    /// How long `text` sounds in Morse code at the speeds of the settings,
    /// with the code's own timing.
    fn sound_length(&self, text: &str) -> Duration {
        let cw = &self.settings.speech.cw;
        let options = textweaver_cw::Options {
            timing: textweaver_cw::Timing::new(cw.wpm, cw.effective_wpm),
            prosigns: cw.prosigns,
        };
        let ms = textweaver_cw::schedule(text, &options).length_ms.max(0.0);
        Duration::from_secs_f64(ms / 1000.0)
    }

    /// When `text`, just handed to [`App::cw_sound`] after `said`, ends
    /// sounding: its start (when it waits to be sent), else what `said`
    /// takes to say and the start delay from now, plus its length.
    fn sound_ends(&self, text: &str, said: &str) -> Instant {
        let start = self
            .cw_practice
            .sending
            .as_ref()
            .map(|(_, at)| *at)
            .unwrap_or_else(|| {
                Instant::now()
                    + speaking_time(said, self.settings.speech.rate.wpm())
                    + Duration::from_millis(u64::from(self.settings.speech.cw.practice_delay_ms))
            });
        start + self.sound_length(text)
    }

    /// Sets the mode for a practice prompt of `purpose`, says `said`, and
    /// gives the prompt with `label`. With `shown`, the status line shows
    /// that in place of `said`, which is still said whole.
    fn practice_prompt(
        &mut self,
        purpose: PromptPurpose,
        label: String,
        said: &str,
        shown: Option<&str>,
    ) -> Effect {
        if !self.mode.is_prompt() {
            self.return_mode = self.mode;
        }
        self.mode = Mode::for_prompt(purpose);
        self.prompt_purpose = purpose;
        match shown {
            Some(shown) => self.tell_shown(said, shown),
            None => self.tell(said),
        }
        Effect::Prompt { label, purpose }
    }

    /// Opens the listening prompt for the round's group, saying `before`
    /// first; `again` says it is sounded again. Then sounds the group and
    /// times its answer: the listening pause after the group has sounded.
    fn open_listen_prompt(&mut self, before: &str, again: bool) -> Vec<Effect> {
        self.open_listen_prompt_shown(before, None, again)
    }

    /// [`open_listen_prompt`](Self::open_listen_prompt), with the status
    /// line showing `shown_before` in place of `before`, which is said
    /// whole: a long answer is said in full and shown cut to one line.
    fn open_listen_prompt_shown(
        &mut self,
        before: &str,
        shown_before: Option<&str>,
        again: bool,
    ) -> Vec<Effect> {
        let Some(round) = self.cw_practice.round.as_ref() else {
            return vec![Effect::Redraw];
        };
        let (n, groups, group) = (round.n, round.groups, round.group.clone());
        // "Listening." was said when the round started: a group's label is
        // the copy round's, "Group 1 of 10.", so the word is not said
        // before every group.
        let id = if again {
            "cw-practice-listen-again"
        } else {
            "cw-practice-group"
        };
        let label = self.msg_args(id, &args!["n" => n, "groups" => groups]);
        let said = join_said(
            (!before.is_empty()).then(|| before.to_owned()),
            label.clone(),
        );
        let shown = shown_before.map(|s| join_said(Some(s.to_owned()), label.clone()));
        let prompt = self.practice_prompt(PromptPurpose::CwListen, label, &said, shown.as_deref());
        self.cw_sound(&group, &said);
        let pause = self.settings.speech.cw.practice_listen_pause_ms.clamp(
            textweaver_store::CW_PRACTICE_LISTEN_PAUSE_MS.0,
            textweaver_store::CW_PRACTICE_LISTEN_PAUSE_MS.1,
        );
        let at = self.sound_ends(&group, &said) + Duration::from_millis(u64::from(pause));
        if let Some(r) = self.cw_practice.round.as_mut() {
            r.answer_at = Some(at);
        }
        vec![prompt]
    }

    /// Opens the echo prompt for the round's group, saying `before` first;
    /// `again` says it is sounded again. Its label never holds the group.
    /// Then sounds the group; keying is taken once it has sounded.
    fn open_echo_prompt(&mut self, before: &str, again: bool) -> Vec<Effect> {
        let Some(round) = self.cw_practice.round.as_mut() else {
            return vec![Effect::Redraw];
        };
        round.turn = Some(SendTurn::default());
        let (n, groups, group) = (round.n, round.groups, round.group.clone());
        let id = if again {
            "cw-practice-echo-again"
        } else {
            "cw-practice-echo-group"
        };
        let label = self.msg_args(id, &args!["n" => n, "groups" => groups]);
        let said = join_said(
            (!before.is_empty()).then(|| before.to_owned()),
            label.clone(),
        );
        let prompt = self.practice_prompt(PromptPurpose::CwEcho, label, &said, None);
        self.cw_sound(&group, &said);
        let at = self.sound_ends(&group, &said);
        if let Some(r) = self.cw_practice.round.as_mut() {
            r.accept_at = Some(at);
        }
        vec![prompt]
    }

    /// The listening prompt's answer, from Enter, Space or JSON-RPC: the
    /// group sounds again and its pause starts again.
    pub(crate) fn answer_cw_listen(&mut self, _text: &str) -> Vec<Effect> {
        if self.cw_practice.round.is_none() {
            return vec![Effect::Redraw];
        }
        self.open_listen_prompt("", true)
    }

    /// Any key but Enter, Space and Escape in the listening prompt: says
    /// how it works, and nothing is typed.
    pub(crate) fn cw_listen_hint(&mut self) -> Vec<Effect> {
        let msg = self.msg("cw-practice-listen-hint");
        self.tell(&msg);
        vec![Effect::Redraw]
    }

    /// A listening group's time has come: its answer is said whole,
    /// spaced, and shown on the status line cut to 40 characters with
    /// "and more" (R17), then the next group, or the round's end.
    fn listen_answer(&mut self) -> Vec<Effect> {
        let Some(round) = self.cw_practice.round.as_mut() else {
            return vec![Effect::Redraw];
        };
        round.answer_at = None;
        round.counted = true;
        let spell = spelled(round.drill, round.words);
        let group = round.group.clone();
        let names: Vec<String> = if spell {
            group
                .chars()
                .filter(|c| !c.is_whitespace())
                .flat_map(char::to_uppercase)
                .map(|c| self.char_name(c))
                .collect()
        } else {
            group.split_whitespace().map(str::to_uppercase).collect()
        };
        let make = |answer: &str, more: bool| {
            let id = if more {
                "cw-practice-listen-more"
            } else {
                "cw-practice-listen-answer"
            };
            self.msg_args(id, &args!["answer" => answer])
        };
        let whole = make(&names.join(" "), false);
        let line = listen_answer_line(&names, &make);
        if self.next_group() {
            let reminder = self.practice_reminder();
            let before = join_said(Some(whole), reminder.clone().unwrap_or_default());
            let shown = join_said(Some(line), reminder.unwrap_or_default());
            let (before, shown) = (before.trim_end(), shown.trim_end());
            return self.open_listen_prompt_shown(before, Some(shown), false);
        }
        // Reached from the tick, not an answer: the prompt goes as an
        // answer would take it.
        if self
            .prompt_model
            .as_ref()
            .is_some_and(|p| p.purpose == PromptPurpose::CwListen)
        {
            self.prompt_model = None;
        }
        if self.mode.is_prompt() && self.prompt_purpose == PromptPurpose::CwListen {
            self.leave_prompt();
        }
        self.finish_round_shown(&whole, Some(&line))
    }

    /// `said`, then the session reminder when it is due.
    fn with_reminder(&mut self, said: String) -> String {
        match self.practice_reminder() {
            Some(r) => format!("{said} {r}"),
            None => said,
        }
    }

    /// The session reminder, once its time is reached: the time of rounds
    /// that counted in this run since it was last said, the round under
    /// way included when it counts, reaches `practice_session_minutes`
    /// (0 is off). Counting then starts again from now.
    fn practice_reminder(&mut self) -> Option<String> {
        let minutes = self
            .settings
            .speech
            .cw
            .practice_session_minutes
            .min(textweaver_store::CW_PRACTICE_SESSION_MINUTES);
        if minutes == 0 {
            return None;
        }
        let now = self.practice_now();
        let current = self
            .cw_practice
            .round
            .as_ref()
            .filter(|r| r.counted)
            .map_or(0.0, |r| {
                now.saturating_duration_since(r.started).as_secs_f64()
            });
        if self.cw_practice.run_seconds + current < f64::from(minutes) * 60.0 {
            return None;
        }
        self.cw_practice.run_seconds = -current;
        Some(self.msg_args("cw-practice-reminder", &args!["minutes" => minutes]))
    }

    /// A round ends: when it counts (a group judged, or in listening
    /// answered), its time goes to this run's count for the reminder and
    /// to the record's time for today. Gives its whole seconds.
    fn account_round_time(&mut self, round: &Round) -> u32 {
        if !round.counted {
            return 0;
        }
        let secs = self
            .practice_now()
            .saturating_duration_since(round.started)
            .as_secs_f64();
        self.cw_practice.run_seconds += secs;
        let whole = u32::try_from(secs.round() as u64).unwrap_or(u32::MAX);
        let date = self.practice_date();
        self.practice_progress().add_time(&date, whole);
        whole
    }

    /// Sends `text` in Morse code after `said` has been spoken, as a
    /// practice group is sent: queued after it when CW is the speech
    /// engine and says textweaver's messages, else timed to follow it, on
    /// CW or on practice's own engine. Stops what was being sent. False
    /// when no CW engine is ready or starting.
    pub(crate) fn cw_sound(&mut self, text: &str, said: &str) -> bool {
        self.stop_practice_sending();
        let on_cw = self.speech.backend_id() == CW;
        if on_cw && self.self_voicing {
            self.speech.say(text.to_owned(), SayMode::Queue);
            return true;
        }
        if !on_cw && self.cw_practice.speech.is_none() && self.cw_practice.starting.is_none() {
            return false;
        }
        let wait = speaking_time(said, self.settings.speech.rate.wpm());
        let delay = Duration::from_millis(u64::from(self.settings.speech.cw.practice_delay_ms));
        self.cw_practice.sending = Some((text.to_owned(), Instant::now() + wait + delay));
        true
    }

    /// True while the tick must come often: an engine starts, text waits
    /// to be sent, or a sending, listening or echo round is under way,
    /// standing still included.
    pub(crate) fn cw_practice_pending(&self) -> bool {
        self.cw_practice.starting.is_some()
            || self.cw_practice.sending.is_some()
            || self
                .cw_practice
                .round
                .as_ref()
                .is_some_and(|r| r.mode != CwPracticeModeChoice::Copy)
    }

    /// The tick (from [`App::tick`]): picks up practice's engine or gives
    /// up on it, sends what waits to be sent, and watches the round: its
    /// prompt, and in a sending round the key.
    pub(crate) fn cw_practice_tick(&mut self, now: Instant) -> Vec<Effect> {
        if let Some(effects) = self.practice_engine_tick(now) {
            return effects;
        }
        if let Some(s) = &self.cw_practice.speech {
            // Its statuses mean nothing to the reader; keep the channel empty.
            while s.try_status().is_some() {}
        }
        if self
            .cw_practice
            .sending
            .as_ref()
            .is_some_and(|(_, at)| now >= *at)
        {
            let s = if self.speech.backend_id() == CW {
                Some(&self.speech)
            } else {
                self.cw_practice.speech.as_ref()
            };
            if let Some(s) = s {
                if let Some((text, at)) = self.cw_practice.sending.take() {
                    s.say(text, SayMode::Interrupt);
                    // Sent late (an engine still starting): a listening
                    // answer and echo's keying wait as long again.
                    let late = now.saturating_duration_since(at);
                    if let Some(r) = self.cw_practice.round.as_mut() {
                        r.answer_at = r.answer_at.map(|t| t + late);
                        r.accept_at = r.accept_at.map(|t| t + late);
                    }
                }
            } else if self.cw_practice.starting.is_none() {
                // No engine is left and none is coming: the text goes, so
                // the tick falls back to its idle rate.
                log::warn!("no CW engine for the practice text; it was dropped");
                self.cw_practice.sending = None;
            }
        }
        let Some(round) = self.cw_practice.round.as_ref() else {
            return Vec::new();
        };
        let purpose = round.purpose();
        let (mode, answer_at, accept_at) = (round.mode, round.answer_at, round.accept_at);
        // A group not yet handed to the engine has not started sounding.
        let unsent = self.cw_practice.sending.is_some();
        match mode {
            CwPracticeModeChoice::Copy | CwPracticeModeChoice::Listen => {
                if !self.practice_prompt_present(purpose) {
                    return self.end_round(Closing::PromptClosed, None);
                }
                if !unsent && answer_at.is_some_and(|at| now >= at) {
                    return self.listen_answer();
                }
                return Vec::new();
            }
            CwPracticeModeChoice::Echo => {
                if let Some(at) = accept_at {
                    if self.practice_key_state().is_none() {
                        return self.practice_keying_lost();
                    }
                    if !self.practice_prompt_present(purpose) {
                        return self.end_round(Closing::PromptClosed, None);
                    }
                    if unsent || now < at {
                        // Keyed while the group still sounds: ignored.
                        if let Some(p) = self
                            .prompt_model
                            .as_mut()
                            .filter(|p| p.purpose == PromptPurpose::CwEcho && !p.text().is_empty())
                        {
                            p.set_text("");
                        }
                        return Vec::new();
                    }
                    if let Some(r) = self.cw_practice.round.as_mut() {
                        r.accept_at = None;
                    }
                    // Keying is taken from now: what still waits from
                    // before, keyed while the group sounded, is dropped
                    // quietly, and the answer is cleared a last time.
                    self.cw_typing_drop_waiting();
                    if let Some(p) = self
                        .prompt_model
                        .as_mut()
                        .filter(|p| p.purpose == PromptPurpose::CwEcho)
                    {
                        p.set_text("");
                    }
                }
            }
            CwPracticeModeChoice::Send => {}
        }
        match self.send_tick() {
            SendStep::Nothing => Vec::new(),
            SendStep::Hint => {
                let msg = self.msg("cw-practice-send-waiting");
                self.tell(&msg);
                vec![Effect::Redraw]
            }
            SendStep::End(text) => {
                // As `answer` does, without pressing a key and without
                // joining the prompt's history.
                self.prompt_model = None;
                self.leave_prompt();
                if mode == CwPracticeModeChoice::Echo {
                    self.answer_cw_echo(&text)
                } else {
                    self.answer_cw_send(&text)
                }
            }
            SendStep::Close(Closing::KeyingLost) => self.practice_keying_lost(),
            SendStep::Close(closing) => self.end_round(closing, None),
        }
    }

    /// The wait for practice's own engine: it ends when the engine
    /// reports, when its thread ends without a word, or after
    /// [`ENGINE_START_LIMIT`] from the first tick. `Some` when a copy round
    /// ended because of it.
    fn practice_engine_tick(&mut self, now: Instant) -> Option<Vec<Effect>> {
        let rx = self.cw_practice.starting.as_ref()?;
        let from = *self.cw_practice.engine_wait_from.get_or_insert(now);
        let failed = match rx.try_recv() {
            Ok(Some(s)) => {
                self.cw_practice.speech = Some(s);
                false
            }
            Ok(None) | Err(TryRecvError::Disconnected) => true,
            Err(TryRecvError::Empty) => {
                if now.saturating_duration_since(from) < ENGINE_START_LIMIT {
                    return None;
                }
                log::warn!("the CW practice engine did not start in time");
                true
            }
        };
        self.cw_practice.starting = None;
        self.cw_practice.engine_wait_from = None;
        if failed && self.speech.backend_id() != CW {
            // Nothing is left to send a waiting text on.
            self.cw_practice.sending = None;
        }
        let sounding = self
            .cw_practice
            .round
            .as_ref()
            .is_some_and(|r| sounded(r.mode));
        (failed && sounding).then(|| self.end_round(Closing::Unavailable, None))
    }

    /// One tick of a sending round, in the order: keying off, the prompt
    /// gone, the turn left alone, then under the guard the hint and the
    /// rest of the key.
    fn send_tick(&mut self) -> SendStep {
        let Some(key) = self.practice_key_state() else {
            return SendStep::Close(Closing::KeyingLost);
        };
        let purpose = self
            .cw_practice
            .round
            .as_ref()
            .map_or(PromptPurpose::CwSend, Round::purpose);
        if !self.practice_prompt_present(purpose) {
            return SendStep::Close(Closing::PromptClosed);
        }
        let guard = !self.confirmation_pending();
        let answer = self
            .prompt_model
            .as_ref()
            .map(|p| p.text())
            .unwrap_or_default();
        let pause = f64::from(self.settings.speech.cw.practice_send_pause_ms.clamp(
            textweaver_store::CW_PRACTICE_SEND_PAUSE_MS.0,
            textweaver_store::CW_PRACTICE_SEND_PAUSE_MS.1,
        ));
        let waiting = self.cw_typed_waiting();
        let Some(turn) = self
            .cw_practice
            .round
            .as_mut()
            .map(|r| r.turn.get_or_insert_with(SendTurn::default))
        else {
            return SendStep::Nothing;
        };
        turn.begin(key.now_ms);
        if send_turn_idle_ms(turn, key, true) >= SEND_IDLE_LIMIT_MS {
            return SendStep::Close(Closing::Idle);
        }
        if !guard {
            turn.away = true;
            return SendStep::Nothing;
        }
        turn.see(&answer, key.now_ms);
        if !waiting && send_turn_over(turn, key, &answer, pause) {
            return SendStep::End(answer);
        }
        if answer.trim().is_empty()
            && !turn.hinted
            && send_turn_idle_ms(turn, key, false) >= SEND_HINT_AFTER_MS
        {
            turn.hinted = true;
            return SendStep::Hint;
        }
        SendStep::Nothing
    }

    /// True while the open prompt is the round's and its model is there.
    /// With [`App::confirmation_pending`] false besides, this is the guard
    /// under which practice reads a sending answer.
    fn practice_prompt_present(&self, purpose: PromptPurpose) -> bool {
        self.mode.is_prompt()
            && self.prompt_purpose == purpose
            && self.prompt_model().is_some_and(|p| p.purpose == purpose)
    }

    /// Keying went off under a sending round: the answer keyed so far is
    /// judged, the round stops, and that is said last.
    fn practice_keying_lost(&mut self) -> Vec<Effect> {
        // In echo, nothing keyed while the group still sounds is judged.
        let (purpose, sounding) = self
            .cw_practice
            .round
            .as_ref()
            .map_or((PromptPurpose::CwSend, false), |r| {
                (r.purpose(), r.accept_at.is_some())
            });
        let answer = self
            .prompt_model()
            .filter(|p| p.purpose == purpose && !sounding)
            .map(|p| p.text())
            .unwrap_or_default();
        let score = (!answer.trim().is_empty()).then(|| self.judge_answer(&answer));
        self.end_round(Closing::KeyingLost, score)
    }

    /// Stops a text waiting to be sent, and practice's own engine.
    pub(crate) fn stop_practice_sending(&mut self) {
        self.cw_practice.sending = None;
        if let Some(s) = &self.cw_practice.speech {
            s.stop();
        }
    }

    /// Escape in a practice prompt: stops the round. Its score is not
    /// kept; what its checked groups showed is.
    pub(crate) fn cw_practice_stop(&mut self) -> Vec<Effect> {
        self.end_round(Closing::Stopped, None)
    }

    /// Ends the round before its last group, as `closing` says: stops
    /// sending, closes its prompt when it ended by itself, speaks what
    /// waited to be typed when keying stays on, saves a record that
    /// changed, says `before` and the closing line, and puts back keying
    /// practice turned on.
    fn end_round(&mut self, closing: Closing, before: Option<String>) -> Vec<Effect> {
        let Some(round) = self.cw_practice.round.take() else {
            return vec![Effect::Redraw];
        };
        self.stop_practice_sending();
        let replaced = matches!(closing, Closing::Replaced { .. });
        if sounded(round.mode) {
            if !replaced && self.speech.backend_id() == CW {
                self.speech.stop();
            }
            if !matches!(closing, Closing::Replaced { sounded: true, .. }) {
                self.release_practice_engine();
            }
        }
        if matches!(
            closing,
            Closing::PromptClosed | Closing::Idle | Closing::KeyingLost | Closing::Unavailable
        ) {
            let purpose = round.purpose();
            if self.mode.is_prompt() && self.prompt_purpose == purpose {
                self.leave_prompt();
            }
            if self.prompt_model().is_some_and(|p| p.purpose == purpose) {
                self.prompt_model = None;
            }
        }
        let gives_back = self.cw_practice.owns_keying
            && !matches!(
                closing,
                Closing::KeyingLost | Closing::Replaced { keyed: true, .. }
            );
        if keyed(round.mode) && !gives_back && closing != Closing::KeyingLost {
            // Keying stays on: nothing keyed for this round lands later.
            self.cw_typing_end(Vec::new());
        }
        self.account_round_time(&round);
        if round.checked || round.counted {
            self.save_practice_progress();
        }
        let line = match closing {
            Closing::Stopped => Some(self.msg("cw-practice-stopped")),
            Closing::PromptClosed => Some(self.msg("cw-practice-prompt-closed")),
            Closing::Idle => {
                Some(self.msg_args("cw-practice-idle", &args!["minutes" => SEND_IDLE_MINUTES]))
            }
            Closing::KeyingLost => Some(self.msg("cw-practice-keying-lost")),
            Closing::Unavailable => Some(self.msg("cw-practice-unavailable")),
            Closing::Replaced { .. } => None,
        };
        if let Some(line) = line {
            let said = join_said(before, line);
            if closing == Closing::Unavailable {
                self.error(&said);
            } else {
                self.tell(&said);
            }
        }
        if closing == Closing::KeyingLost {
            self.cw_practice.owns_keying = false;
        }
        if gives_back {
            self.give_back_keying();
        }
        vec![Effect::Redraw]
    }

    /// Turns off keying practice turned on, and says so last.
    fn give_back_keying(&mut self) {
        self.cw_practice.owns_keying = false;
        self.practice_keying_stop();
        let msg = self.msg("cw-keying-off");
        self.tell(&msg);
    }

    /// Lets practice's own engine go (on a helper thread, as stopping it
    /// waits for its thread), so it does not hold the audio device.
    pub(crate) fn release_practice_engine(&mut self) {
        if let Some(s) = self.cw_practice.speech.take() {
            let _ = std::thread::Builder::new()
                .name("textweaver-cw-practice-end".into())
                .spawn(move || drop(s));
        }
    }

    /// The quiet start of keying, or the stand-in's answer.
    fn practice_keying_start(&mut self) -> QuietStart {
        match self.cw_practice.keying_stand_in {
            Some(k) => k.start,
            None => self.cw_keying_start_quiet(),
        }
    }

    /// The quiet stop of keying, or the stand-in's count of stops.
    fn practice_keying_stop(&mut self) {
        match self.cw_practice.keying_stand_in.as_mut() {
            Some(k) => k.stops += 1,
            None => self.cw_keying_stop_quiet(),
        }
    }

    /// The key's state, or the stand-in's.
    fn practice_key_state(&self) -> Option<CwKeyState> {
        match self.cw_practice.keying_stand_in {
            Some(k) => k.state,
            None => self.cw_key_state(),
        }
    }

    /// The copy prompt's answer.
    pub(crate) fn answer_cw_copy(&mut self, text: &str) -> Vec<Effect> {
        if self.cw_practice.round.is_none() {
            return vec![Effect::Redraw];
        }
        if text.trim().is_empty() {
            return self.open_copy_prompt("", true);
        }
        let score = self.judge_answer(text);
        if self.next_group() {
            let before = self.with_reminder(score);
            return self.open_copy_prompt(&before, false);
        }
        self.finish_round(&score)
    }

    /// The echo prompt's answer, from Enter or from the rest of the key.
    /// Empty, or keyed while the group still sounds, sounds the group
    /// again in Morse code and never says it. What still waited to be
    /// typed is spoken first, never typed into the next prompt.
    pub(crate) fn answer_cw_echo(&mut self, text: &str) -> Vec<Effect> {
        let Some(round) = self.cw_practice.round.as_ref() else {
            return vec![Effect::Redraw];
        };
        let sounding = round.accept_at.is_some();
        self.cw_typing_end(Vec::new());
        if sounding || text.trim().is_empty() {
            return self.open_echo_prompt("", true);
        }
        let score = self.judge_answer(text);
        if self.next_group() {
            let before = self.with_reminder(score);
            return self.open_echo_prompt(&before, false);
        }
        self.finish_round(&score)
    }

    /// The sending prompt's answer, from Enter or from the rest of the
    /// key. What still waited to be typed is spoken first, never typed
    /// into the next prompt.
    pub(crate) fn answer_cw_send(&mut self, text: &str) -> Vec<Effect> {
        if self.cw_practice.round.is_none() {
            return vec![Effect::Redraw];
        }
        self.cw_typing_end(Vec::new());
        if text.trim().is_empty() {
            return self.open_send_prompt("", true);
        }
        let score = self.judge_answer(text);
        if self.next_group() {
            let before = self.with_reminder(score);
            return self.open_send_prompt(&before, false);
        }
        self.finish_round(&score)
    }

    /// Moves the round to its next group; false after the last.
    fn next_group(&mut self) -> bool {
        let Some(round) = self.cw_practice.round.as_mut() else {
            return false;
        };
        if round.n >= round.groups {
            return false;
        }
        round.n += 1;
        let next = self.draw_group();
        if let Some(r) = self.cw_practice.round.as_mut() {
            r.group = next;
        }
        true
    }

    /// Checks `answer` against the round's group: folded, checked, its
    /// outcomes recorded in the round's mode, its counts added. Gives the
    /// score as said.
    fn judge_answer(&mut self, answer: &str) -> String {
        let Some(round) = self.cw_practice.round.as_ref() else {
            return String::new();
        };
        let group = round.group.clone();
        let mode = round.recorded().unwrap_or(CwPracticeMode::Copy);
        let spell = spelled(round.drill, round.words);
        let folded = training::keyed_answer(answer);
        let check = training::check(&group, &folded);
        let progress = self.practice_progress();
        for (c, stood, missed) in training::outcomes(&group, &check) {
            progress.record_character(c, mode, stood.saturating_sub(missed), missed);
        }
        if let Some((sent, answered)) = confusion_pair(&group, &folded, &check) {
            progress.record_confusion(sent, answered, mode);
        }
        if let Some(r) = self.cw_practice.round.as_mut() {
            r.correct += check.correct;
            r.total += check.total;
            r.checked = true;
            r.counted = true;
        }
        match mode {
            CwPracticeMode::Copy => self.check_said(&check, &group, spell),
            CwPracticeMode::Send => self.send_check_said(&check, &folded, spell),
        }
    }

    /// The last group was answered: says the round's score, adds a Koch
    /// character when a copy round reached the pass mark, keeps the score,
    /// and puts back keying practice turned on.
    fn finish_round(&mut self, last: &str) -> Vec<Effect> {
        self.finish_round_shown(last, None)
    }

    /// [`finish_round`](Self::finish_round), with the status line showing
    /// `shown_last` in place of `last`, which is said whole (a listening
    /// round's long last answer).
    fn finish_round_shown(&mut self, last: &str, shown_last: Option<&str>) -> Vec<Effect> {
        // Its time is in the reminder's count from here on.
        let reminder = self.practice_reminder();
        let Some(round) = self.cw_practice.round.take() else {
            return vec![Effect::Redraw];
        };
        if sounded(round.mode) {
            self.release_practice_engine();
        }
        let seconds = self.account_round_time(&round);
        let Some(recorded) = round.recorded() else {
            // Listening keeps no score; its time is kept.
            let done = self.msg_args("cw-practice-listen-done", &args!["groups" => round.groups]);
            let line = |first: &str| {
                let mut said = format!("{first} {done}");
                if let Some(r) = &reminder {
                    said = format!("{said} {r}");
                }
                said
            };
            let said = line(last);
            let shown = line(shown_last.unwrap_or(last));
            self.save_practice_progress();
            self.tell_shown(&said, &shown);
            return vec![Effect::Redraw];
        };
        let percent = training::percent(round.correct, round.total);
        let mut said = format!(
            "{last} {}",
            self.msg_args(
                "cw-practice-round",
                &args![
                    "correct" => round.correct,
                    "total" => round.total,
                    "percent" => percent
                ],
            )
        );
        let threshold = self.settings.speech.cw.practice_threshold;
        // Sending a character well does not show it is known by ear.
        if round.drill == Drill::Koch && round.mode == CwPracticeModeChoice::Copy {
            let passed = training::passes(round.correct, round.total, threshold);
            let next = if passed && round.lesson < round.order.lessons() {
                let lesson = round.lesson + 1;
                self.practice_progress()
                    .set_lesson(round.order.order, lesson);
                let new = order_characters(&round.order.chars, lesson)
                    .last()
                    .map(|&c| self.char_name(c))
                    .unwrap_or_default();
                self.msg_args(
                    "cw-practice-added",
                    &args!["lesson" => lesson, "new" => new],
                )
            } else if passed {
                self.msg("cw-practice-all-learned")
            } else {
                self.msg_args("cw-practice-not-yet", &args!["threshold" => threshold])
            };
            said = format!("{said} {next}");
        }
        if let Some(r) = reminder {
            said = format!("{said} {r}");
        }
        let date = self.practice_date();
        let score = PracticeScore {
            at: textweaver_store::now_ts(),
            drill: round.drill,
            lesson: (round.drill == Drill::Koch).then_some(round.lesson),
            correct: round.correct,
            total: round.total,
            mode: recorded,
            words: if round.drill == Drill::Words {
                round.words
            } else {
                WordSource::List
            },
            order: if round.drill == Drill::Words {
                CwPracticeOrder::Lcwo
            } else {
                round.order.order
            },
            seconds,
            date,
        };
        self.practice_progress().record(score);
        self.save_practice_progress();
        self.tell(&said);
        if self.cw_practice.owns_keying {
            self.give_back_keying();
        }
        vec![Effect::Redraw]
    }

    /// Queues `cw-practice.json` for writing, unless it could not be read
    /// this session.
    fn save_practice_progress(&mut self) {
        if self.cw_practice.read_only {
            return;
        }
        let (Some(paths), Some(progress)) = (self.paths.clone(), self.cw_practice.progress.clone())
        else {
            return;
        };
        self.writer.send(crate::writer::Job::CwPractice {
            paths,
            progress: Box::new(progress),
        });
    }

    /// Quitting (from [`App::shutdown`]): a round under way keeps what its
    /// checked groups earned. Says nothing; writes nothing when the file
    /// could not be read this session.
    pub(crate) fn cw_practice_shutdown(&mut self) {
        if self.cw_practice.round.as_ref().is_some_and(|r| r.checked) {
            self.save_practice_progress();
        }
    }

    /// The writer could not save the practice file: said once in a
    /// session, as an error.
    pub(crate) fn cw_practice_save_failed(&mut self, error: &str) {
        if std::mem::replace(&mut self.cw_practice.save_failure_said, true) {
            return;
        }
        let msg = self.msg_args("cw-practice-save-failed", &args!["error" => error]);
        self.error(&msg);
    }

    /// A character as said and shown: letters and figures as themselves,
    /// each of the eighteen punctuation marks of the code table by name
    /// ("period"), and the stand-in for another prosign as "prosign".
    pub(crate) fn char_name(&self, c: char) -> String {
        let id = match c {
            '.' => "cw-char-period",
            ',' => "cw-char-comma",
            '=' => "cw-char-equals",
            '/' => "cw-char-slash",
            '?' => "cw-char-question",
            ':' => "cw-char-colon",
            '\'' => "cw-char-apostrophe",
            '-' => "cw-char-hyphen",
            '(' => "cw-char-open-bracket",
            ')' => "cw-char-close-bracket",
            '"' => "cw-char-quote",
            '+' => "cw-char-plus",
            '@' => "cw-char-at",
            '!' => "cw-char-exclamation",
            '&' => "cw-char-ampersand",
            ';' => "cw-char-semicolon",
            '_' => "cw-char-underscore",
            '$' => "cw-char-dollar",
            '<' => "cw-char-prosign",
            _ => return c.to_string(),
        };
        self.msg(id)
    }

    /// `text` as written in a prompt or a score: one character at a time
    /// by name when `spell`, else as words in capitals.
    fn written(&self, text: &str, spell: bool) -> String {
        if spell {
            text.chars()
                .filter(|c| !c.is_whitespace())
                .flat_map(char::to_uppercase)
                .map(|c| self.char_name(c))
                .collect::<Vec<_>>()
                .join(" ")
        } else {
            text.split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .to_uppercase()
        }
    }

    /// The score of one copied group in words: "9 of 10. Missed: K as R.
    /// Sent: ...", or "5 of 5, all correct."
    fn check_said(&self, check: &Check, group: &str, spell: bool) -> String {
        if check.perfect() {
            return self.msg_args(
                "cw-practice-perfect",
                &args!["correct" => check.correct, "total" => check.total],
            );
        }
        let missed: Vec<String> = check
            .misses
            .iter()
            .map(|m| match *m {
                Miss::Wrong { sent, typed } => self.msg_args(
                    "cw-practice-wrong",
                    &args!["sent" => self.char_name(sent), "typed" => self.char_name(typed)],
                ),
                Miss::Missing(sent) => self.msg_args(
                    "cw-practice-missing",
                    &args!["sent" => self.char_name(sent)],
                ),
                Miss::Extra(typed) => self.msg_args(
                    "cw-practice-extra",
                    &args!["typed" => self.char_name(typed)],
                ),
            })
            .collect();
        self.msg_args(
            "cw-practice-score",
            &args![
                "correct" => check.correct,
                "total" => check.total,
                "missed" => missed.join(", "),
                "sent" => self.written(group, spell)
            ],
        )
    }

    /// The score of one sent group in words: "4 of 5. Missed: K keyed as
    /// R. You keyed: ...", or "5 of 5, all correct."
    fn send_check_said(&self, check: &Check, keyed: &str, spell: bool) -> String {
        if check.perfect() {
            return self.msg_args(
                "cw-practice-perfect",
                &args!["correct" => check.correct, "total" => check.total],
            );
        }
        let missed: Vec<String> = check
            .misses
            .iter()
            .map(|m| match *m {
                Miss::Wrong { sent, typed } => self.msg_args(
                    "cw-practice-send-wrong",
                    &args!["sent" => self.char_name(sent), "typed" => self.char_name(typed)],
                ),
                Miss::Missing(sent) => self.msg_args(
                    "cw-practice-send-missing",
                    &args!["sent" => self.char_name(sent)],
                ),
                Miss::Extra(typed) => self.msg_args(
                    "cw-practice-extra",
                    &args!["typed" => self.char_name(typed)],
                ),
            })
            .collect();
        self.msg_args(
            "cw-practice-send-score",
            &args![
                "correct" => check.correct,
                "total" => check.total,
                "missed" => missed.join(", "),
                "keyed" => self.written(keyed, spell)
            ],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speaking_time_follows_the_rate() {
        // 60 characters, ten words, at 200 words per minute: 3 seconds.
        assert_eq!(
            speaking_time(&"x".repeat(60), 200),
            Duration::from_millis(3000)
        );
        assert_eq!(speaking_time("", 200), Duration::ZERO);
    }

    fn key(tone_on: bool, last_end: Option<f64>, now: f64) -> CwKeyState {
        CwKeyState {
            tone_on,
            last_tone_end_ms: last_end,
            now_ms: now,
        }
    }

    fn turn(opened: f64, changed: Option<f64>) -> SendTurn {
        SendTurn {
            opened_ms: Some(opened),
            changed_ms: changed,
            ..SendTurn::default()
        }
    }

    /// One case for each clause of the rest, each a millisecond short and
    /// exact. The pause is 3000; the last tone ended at 1000.
    #[test]
    fn the_rest_of_the_key_ends_a_turn_and_not_before() {
        let pause = 3000.0;
        let typed = turn(0.0, Some(1000.0));
        // Exact, and a millisecond short of the silence.
        assert!(send_turn_over(
            &typed,
            key(false, Some(1000.0), 4000.0),
            "K",
            pause
        ));
        assert!(!send_turn_over(
            &typed,
            key(false, Some(1000.0), 3999.0),
            "K",
            pause
        ));
        // A blank answer, or white space only.
        assert!(!send_turn_over(
            &typed,
            key(false, Some(1000.0), 9000.0),
            "",
            pause
        ));
        assert!(!send_turn_over(
            &typed,
            key(false, Some(1000.0), 9000.0),
            "  ",
            pause
        ));
        // A tone on.
        assert!(!send_turn_over(
            &typed,
            key(true, Some(1000.0), 9000.0),
            "K",
            pause
        ));
        // No tone has ended since the turn began; then one just has.
        assert!(!send_turn_over(
            &turn(1001.0, Some(1001.0)),
            key(false, Some(1000.0), 9000.0),
            "K",
            pause
        ));
        assert!(!send_turn_over(
            &turn(0.0, Some(1000.0)),
            key(false, None, 9000.0),
            "K",
            pause
        ));
        assert!(send_turn_over(
            &turn(1000.0, Some(1000.0)),
            key(false, Some(1000.0), 4000.0),
            "K",
            pause
        ));
        // The answer changed after the tone: the stillness counts from it.
        let late = turn(0.0, Some(1001.0));
        assert!(!send_turn_over(
            &late,
            key(false, Some(1000.0), 4000.0),
            "K",
            pause
        ));
        assert!(send_turn_over(
            &late,
            key(false, Some(1000.0), 4001.0),
            "K",
            pause
        ));
        // The last tone typed nothing: the grace of 2 seconds is added.
        let nothing = turn(0.0, Some(999.0));
        assert!(!send_turn_over(
            &nothing,
            key(false, Some(1000.0), 5999.0),
            "K",
            pause
        ));
        assert!(send_turn_over(
            &nothing,
            key(false, Some(1000.0), 6000.0),
            "K",
            pause
        ));
        // An answer never seen to change counts from the turn's start, and
        // needs the grace too.
        let never = turn(0.0, None);
        assert!(!send_turn_over(
            &never,
            key(false, Some(1000.0), 5999.0),
            "K",
            pause
        ));
        assert!(send_turn_over(
            &never,
            key(false, Some(1000.0), 6000.0),
            "K",
            pause
        ));
    }

    #[test]
    fn a_turn_left_alone_is_measured_from_the_latest_event() {
        let t = turn(0.0, Some(2000.0));
        assert_eq!(
            send_turn_idle_ms(&t, key(false, Some(1000.0), 10_000.0), true),
            8000.0
        );
        assert_eq!(
            send_turn_idle_ms(&t, key(false, Some(1000.0), 10_000.0), false),
            9000.0
        );
        // No tone yet: from the start of the turn.
        assert_eq!(
            send_turn_idle_ms(&turn(500.0, None), key(false, None, 10_000.0), true),
            9500.0
        );
        // A tone later than the change.
        assert_eq!(
            send_turn_idle_ms(&t, key(false, Some(3000.0), 10_000.0), true),
            7000.0
        );
        // A turn not yet begun has been left alone for no time.
        assert_eq!(
            send_turn_idle_ms(&SendTurn::default(), key(false, None, 10_000.0), true),
            0.0
        );
    }

    #[test]
    fn the_stillness_starts_again_when_the_guard_comes_back() {
        let mut t = SendTurn::default();
        t.begin(0.0);
        t.see("K", 100.0);
        assert_eq!(t.changed_ms, Some(100.0));
        // The same answer at a later guarded tick changes nothing.
        t.see("K ", 200.0);
        assert_eq!(t.changed_ms, Some(100.0));
        // A tick away, then back with the same answer.
        t.away = true;
        t.begin(4000.0);
        t.see("K", 5000.0);
        assert_eq!(t.changed_ms, Some(5000.0));
        assert_eq!(t.opened_ms, Some(0.0));
        assert!(!t.away);
    }

    #[test]
    fn every_punctuation_mark_has_a_name_and_no_letter_has() {
        let app = App::new(crate::AppConfig::for_tests());
        let marks: Vec<char> = textweaver_cw::table::entries()
            .filter_map(|(s, _)| match s {
                textweaver_cw::table::Symbol::Char(c) if c.is_ascii_punctuation() => Some(c),
                _ => None,
            })
            .collect();
        assert_eq!(marks.len(), 18, "{marks:?}");
        for c in marks {
            let name = app.char_name(c);
            assert_ne!(name, c.to_string(), "{c} has no name");
            assert!(
                name.chars().all(|n| n.is_alphabetic() || n == ' '),
                "{c}: {name}"
            );
        }
        assert_eq!(app.char_name('<'), "prosign");
        assert_eq!(app.char_name('Ä'), "Ä");
        assert_eq!(app.char_name('K'), "K");
        assert_eq!(app.char_name('7'), "7");
        assert_eq!(app.char_name('#'), "#");
    }

    /// The practice spec's Assumed 15: `cw_typing_end` while keying stays
    /// on says what waited and harms nothing; the next keyed character
    /// lands as usual.
    #[test]
    fn assumed_15_ending_the_queue_while_keying_stays_on_harms_nothing() {
        use crate::a11y::{LogAnnouncer, Shared};
        use textweaver_cw::{Decoded, Keyed};
        let (speech, _log) = crate::testing::recording_service().unwrap();
        let said = Shared::new(LogAnnouncer::default());
        let mut settings = textweaver_store::Settings::default();
        crate::testing::morse_features_on(&mut settings);
        let mut app = App::new(crate::AppConfig {
            speech,
            self_voicing: true,
            announcer: Box::new(said.clone()),
            settings,
            ..crate::AppConfig::for_tests()
        });
        app.cw_keying_stepped();
        app.set_cw_frontend_fields(true);
        app.cw_open_prompt(PromptPurpose::CwCopy);
        app.dispatch(crate::Command::Action(ActionId::CwKeying));
        app.cw_feed(&[Decoded::Char(Keyed::Text("k"))]);
        app.cw_typing_end(Vec::new());
        let texts: Vec<String> = said
            .lock()
            .log
            .iter()
            .map(|(t, _)| t.chars().filter(|c| c.is_ascii()).collect())
            .collect();
        assert_eq!(texts.last().map(String::as_str), Some("k not typed."));
        assert!(app.cw_keying_active());
        assert!(app.take_cw_typed().is_empty());
        app.cw_feed(&[Decoded::Char(Keyed::Text("m"))]);
        assert_eq!(app.take_cw_typed().len(), 1);
    }

    /// The practice spec's R56 to R58: the two names the code tree uses.
    /// A unit test, since both are `pub(crate)`.
    #[test]
    fn the_practice_names_for_the_tree_hold() {
        use textweaver_speech::Caps;
        let wait = |log: &crate::testing::SpeechLog, n: usize| {
            let deadline = Instant::now() + Duration::from_secs(10);
            while log.texts().len() < n && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(2));
            }
            log.texts()
        };
        let cw_app = || {
            let (speech, log) = crate::testing::recording_service_with(CW, Caps::RAW_TEXT).unwrap();
            let mut app = App::new(crate::AppConfig {
                speech,
                self_voicing: true,
                ..crate::AppConfig::for_tests()
            });
            let _ = app.update_settings(|s| {
                crate::testing::learning_tools_on(s);
                s.speech.cw.practice_groups = 2;
                s.speech.cw.practice_group = 5;
            });
            app.seed_cw_practice(11);
            (app, log)
        };

        // No round: cw_sound sends its text on the CW engine.
        let (mut app, log) = cw_app();
        assert!(!app.cw_practice_running());
        let n = log.texts().len();
        assert!(app.cw_sound("K", "Kilo"));
        let texts = wait(&log, n + 1);
        assert_eq!(texts.last().map(String::as_str), Some("K"));
        assert!(!app.cw_practice_running());

        // A copy round runs until it is stopped; its group is still sent.
        let n = log.texts().len();
        app.dispatch(crate::Command::Action(ActionId::CwPracticeKoch));
        assert!(app.cw_practice_running());
        let texts = wait(&log, n + 2);
        let group = &texts[n + 1];
        assert!(
            !group.is_empty() && group.chars().all(|c| matches!(c, 'K' | 'M')),
            "{texts:?}"
        );
        app.dispatch(crate::Command::Cancel);
        assert!(!app.cw_practice_running());

        // A sending round, with keying the stand-in.
        let _ = app.update_settings(|s| s.speech.cw.practice_mode = CwPracticeModeChoice::Send);
        app.set_cw_practice_keying(Some(PracticeKeying {
            start: QuietStart::Started,
            state: Some(CwKeyState {
                tone_on: false,
                last_tone_end_ms: None,
                now_ms: 0.0,
            }),
            stops: 0,
        }));
        app.dispatch(crate::Command::Action(ActionId::CwPracticeKoch));
        assert!(app.cw_practice_running());
        app.dispatch(crate::Command::Cancel);
        assert!(!app.cw_practice_running());

        // No CW engine and none of practice's own: nothing to send on.
        let (speech, _log) = crate::testing::recording_service().unwrap();
        let mut app = App::new(crate::AppConfig {
            speech,
            ..crate::AppConfig::for_tests()
        });
        assert!(!app.cw_sound("K", "Kilo"));
    }

    /// Review, Should fix 2: text waiting to be sent never waits for ever
    /// once no engine is left, so the tick falls back to its idle rate.
    #[test]
    fn a_waiting_text_with_no_engine_left_is_dropped() {
        let not_cw = || {
            let (speech, _log) = crate::testing::recording_service().unwrap();
            App::new(crate::AppConfig {
                speech,
                ..crate::AppConfig::for_tests()
            })
        };

        // Practice's engine fails while the text waits: the text goes at
        // once, before its time to be sent has come.
        let mut app = not_cw();
        let (tx, rx) = std::sync::mpsc::channel();
        app.set_cw_practice_starting(rx);
        assert!(app.cw_sound("K", "Kilo"));
        assert!(app.cw_practice_pending());
        let now = Instant::now();
        drop(tx);
        app.cw_practice_tick(now);
        assert!(!app.cw_practice_pending());

        // Practice's engine is let go while the text waits: when its time
        // comes, nothing can take it, and it goes.
        let mut app = not_cw();
        let (engine, _log) = crate::testing::recording_service_as(CW).unwrap();
        app.set_cw_practice_speech(engine);
        assert!(app.cw_sound("K", "Kilo"));
        app.release_practice_engine();
        app.cw_practice_tick(Instant::now() + Duration::from_secs(3600));
        assert!(!app.cw_practice_pending());
    }
}

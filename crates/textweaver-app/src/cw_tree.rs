//! The Morse code tree (beta 7, plan task 3.6): the code table as a tree
//! to walk, for learning, by keyboard, by Morse key and by clicking.
//!
//! - **A list of six rows.** In the app core the tree is an app list
//!   titled "Morse code tree" ([`ListKind::CwTree`]), so every frontend
//!   shows it and speaks it as it does every list. Each row begins with
//!   the word that says what it is, and the place is always row 1: "K.
//!   dah dit dah.", then "Dit: C", "Dah: Y", "Back: N", "Show: all 68
//!   codes" and "Keying: off". Every line has its meaning in its first 40
//!   characters, in words.
//! - **Walking by keyboard.** The left bracket goes to the dit child, the
//!   right bracket to the dah child, Left or Backspace back, Home to the
//!   start; Space and Enter on row 1 say the place again; any other
//!   character finds its node. Up and Down move among the rows. Enter on
//!   a row makes its move, changes the view (row 5) or runs the keying
//!   command (row 6). Escape closes the tree.
//! - **Walking by Morse key.** While the tree is open it takes every keyed
//!   value before the router ([`App::cw_before_router`]), so nothing keyed
//!   is typed and nothing keyed acts as a command, and nothing keyed is
//!   dropped: the tree follows the path under way element by element
//!   (`Decoder::pending_code`, sent by the keying thread while the tree
//!   is open), and at the rest says what was reached and goes back to the
//!   start ("Start. Last keyed: K."). The character under way when keying
//!   turns off is said too.
//! - **One voice.** A frontend whose list rows a screen reader follows by
//!   itself says so ([`App::set_cw_tree_rows_read`]); while it does and
//!   textweaver's own voice does not say its messages, a change of place
//!   is left to the screen reader reading the changed row. Otherwise the
//!   app core says it, and the list is shown again quietly.
//! - **Sound.** With `[speech.cw] tree_sound` on, a move made by a key, a
//!   click or finding sounds the code of the new place on the CW engine
//!   practice uses ([`App::cw_sound`]); a keyed move never, since the
//!   sidetone sounded it. With no engine, "No tone for the tree. Words
//!   only." is said once.
//! - **The lesson view** (`[speech.cw] tree_lesson_only`, or Enter on row
//!   5) walks and draws only the characters of the Koch lesson; what is
//!   keyed is always taken from the whole tree.

use std::time::{Duration, Instant};

use textweaver_a11y::{Importance, Priority, Verbosity};
use textweaver_cw::extended::{Editing, code_words};
use textweaver_cw::{Code, Decoded, Keyed, Symbol};
use textweaver_lexicon::args;
use textweaver_store::{CW_TREE_ZOOM, CW_TREE_ZOOM_STEP, CwTreeViewMode, cw_tree_zoom_step};

use crate::app::{App, ListKind};
use crate::command::Effect;
use crate::cw_tree_model::{CodeTree, find};
use crate::list_model::ListKey;

/// The engine id of CW.
const CW: &str = textweaver_engines::cw::BACKEND_ID;

/// How long the tree waits for practice's engine before it says it has
/// no tone.
const ENGINE_WAIT: Duration = Duration::from_secs(5);

/// The cells of a Braille display line: every line fits in them.
const LINE_CELLS: usize = 40;

/// Past this many elements a code that is no code is said by its count.
const WORDS_MAX: usize = 7;

/// The rows, in order.
const ROW_PLACE: usize = 0;
const ROW_DIT: usize = 1;
const ROW_DAH: usize = 2;
const ROW_BACK: usize = 3;
const ROW_VIEW: usize = 4;
const ROW_KEYING: usize = 5;
/// How many rows the tree's list has.
const ROWS: usize = 6;

/// A move in the code tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CwTreeMove {
    /// To the dit child.
    Dit,
    /// To the dah child.
    Dah,
    /// To the parent.
    Back,
    /// To the start.
    Start,
    /// To this node: a click, or a screen reader's action.
    To(Code),
    /// To the node of this typed character.
    Find(char),
    /// Say the place again.
    Again,
}

/// A change of the size of a frontend's drawing of the tree
/// ([`App::cw_tree_size`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CwTreeSize {
    /// One zoom step larger: the larger text key, Page Up, Zoom in. From
    /// the whole tree, it follows the place.
    Larger,
    /// One zoom step smaller: the smaller text key, Page Down, Zoom out.
    Smaller,
    /// The whole tree: the text size reset key.
    Whole,
    /// Between the whole tree and following the place: End, and the view
    /// button.
    Switch,
}

/// What a frontend's drawing has in view at the whole-tree size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CwTreeFit {
    /// The whole-tree cell, in percent of the 32 pixel cell.
    pub percent: u16,
    /// The whole tree fits at that size; when not, it is at the smallest
    /// size and scrolls.
    pub fits: bool,
}

/// What a size change says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SizeSaid {
    /// "Whole tree in view.", or that it scrolls.
    Whole,
    /// "Follow my place. Zoom 100 percent."
    Follow,
    /// Following the place, at the largest zoom.
    FollowLargest,
    /// Following the place, at the smallest zoom.
    FollowSmallest,
    /// "Zoom 125 percent."
    Zoom,
    /// At the largest zoom.
    Largest,
    /// At the smallest zoom.
    Smallest,
}

/// The view and zoom after `op` from `view` at `zoom`, and what is said.
/// Leaving the whole tree by a zoom step starts from the step nearest the
/// whole tree's size in view (`fit.percent`), never below the smallest,
/// and takes the step from there. Pure: no window.
pub fn tree_size(
    view: CwTreeViewMode,
    zoom: u16,
    op: CwTreeSize,
    fit: CwTreeFit,
) -> (CwTreeViewMode, u16, SizeSaid) {
    use CwTreeViewMode::{Follow, Whole};
    let (lo, hi, _) = CW_TREE_ZOOM;
    let zoom = cw_tree_zoom_step(zoom);
    let step = |from: u16, larger: bool| {
        if larger {
            from.saturating_add(CW_TREE_ZOOM_STEP).min(hi)
        } else {
            from.saturating_sub(CW_TREE_ZOOM_STEP).max(lo)
        }
    };
    match (op, view) {
        (CwTreeSize::Larger | CwTreeSize::Smaller, Whole) => {
            let from = cw_tree_zoom_step(fit.percent);
            let to = step(from, op == CwTreeSize::Larger);
            // At a limit, the limit is said too, so a press that leaves
            // the whole tree is never heard as a size that grew or shrank
            // when it could not.
            let said = if op == CwTreeSize::Larger && to == hi {
                SizeSaid::FollowLargest
            } else if op == CwTreeSize::Smaller && to == lo {
                SizeSaid::FollowSmallest
            } else {
                SizeSaid::Follow
            };
            (Follow, to, said)
        }
        (CwTreeSize::Larger | CwTreeSize::Smaller, Follow) => {
            let to = step(zoom, op == CwTreeSize::Larger);
            let said = if to == hi {
                SizeSaid::Largest
            } else if to == lo {
                SizeSaid::Smallest
            } else {
                SizeSaid::Zoom
            };
            (Follow, to, said)
        }
        (CwTreeSize::Whole, _) | (CwTreeSize::Switch, Follow) => (Whole, zoom, SizeSaid::Whole),
        (CwTreeSize::Switch, Whole) => (Follow, zoom, SizeSaid::Follow),
    }
}

/// What a frontend draws.
pub struct CwTreeView<'a> {
    /// The tree of the view: the whole table, or the lesson's.
    pub tree: &'a CodeTree,
    /// The place, or the path being keyed.
    pub at: Code,
    /// The node last reached by the Morse key; only a node.
    pub last_keyed: Option<Code>,
    /// The lesson shown; `None` for all codes.
    pub lesson: Option<u8>,
}

/// What the Morse key reached last, as row 1 names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LastKeyed {
    /// A node of the whole tree.
    Node(Code),
    /// An extended code, by its name.
    Editing(Editing),
    /// A code that is no node.
    NotCode,
}

/// Practice's CW engine, as the tree finds it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Engine {
    Ready,
    Starting,
    None,
}

/// The tree's state, while its list is the list shown.
#[derive(Debug)]
pub(crate) struct CwTreeState {
    /// The whole table.
    full: CodeTree,
    /// The lesson view: the lesson and its tree.
    lesson: Option<(u8, CodeTree)>,
    /// The place, or the path being keyed (maybe no node).
    at: Code,
    /// What the Morse key reached last.
    last: Option<LastKeyed>,
    /// The rows must be shown again at the next tick, focused on this row.
    stale: Option<usize>,
    /// Row 6 as last shown.
    keying_shown: bool,
    /// The opening message, which the Help key repeats.
    intro: String,
    /// The first tick, for the wait for practice's engine.
    opened: Option<Instant>,
    /// Waiting for practice's engine to arrive.
    waiting_engine: bool,
    /// "No tone" was said.
    no_sound_said: bool,
    /// Tests: what the tree asked to be sounded, in order.
    sounded: Vec<String>,
    /// The keyed path as the keying thread last sent it, before it is
    /// placed; `None` between characters.
    path: Option<Code>,
    /// A rest is waiting to be shown: a second rest before the rows are
    /// shown again would leave row 1 as the first made it.
    rest_unshown: bool,
    /// The list closed while a character was being keyed: the state is
    /// kept only to take that one character (see `cw_tree_keyed`).
    closing: bool,
}

impl CwTreeState {
    /// The tree of the view.
    fn view(&self) -> &CodeTree {
        self.lesson.as_ref().map_or(&self.full, |(_, t)| t)
    }

    /// The tree walked from the place: the view's when the place is in
    /// it, else the whole tree (a keyed path outside the lesson).
    fn walked(&self) -> (&CodeTree, bool) {
        match &self.lesson {
            Some((_, t)) if t.node(self.at).is_some() => (t, true),
            _ => (&self.full, false),
        }
    }

    /// `code` as the place: eight or more dits are the error sign's node.
    fn placed(code: Code) -> Code {
        let all_dits = (0..code.elements()).all(|i| !code.is_dah(i));
        if all_dits && code.elements() >= 8 {
            Code::parse("........").unwrap_or(code)
        } else {
            code
        }
    }
}

/// `line` within [`LINE_CELLS`]: past it, its last full stop is left out.
fn fitted(line: String) -> String {
    if line.chars().count() > LINE_CELLS
        && let Some(short) = line.strip_suffix('.')
    {
        return short.to_owned();
    }
    line
}

impl App {
    // ---- What frontends call ----

    /// The tree, while its list is the list shown.
    pub fn cw_tree_view(&self) -> Option<CwTreeView<'_>> {
        let t = self.cw_tree_live()?;
        Some(CwTreeView {
            tree: t.view(),
            at: t.at,
            last_keyed: match t.last {
                Some(LastKeyed::Node(c)) => Some(c),
                _ => None,
            },
            lesson: t.lesson.as_ref().map(|(l, _)| *l),
        })
    }

    /// A node's line in the view, as said and as its accessible name:
    /// "K. dah dit dah.", "Empty. dah dah dah dah.", "Not in this lesson.
    /// dah dit."; the start is row 1's line.
    pub fn cw_tree_line(&self, code: Code) -> String {
        let Some(t) = self.cw_tree_live() else {
            return String::new();
        };
        if code == Code::EMPTY {
            return self.cw_tree_start_line(t);
        }
        let lesson = t.lesson.is_some() && t.view().node(code).is_some();
        self.cw_tree_node_line(t, code, lesson)
    }

    /// "Dit branch from N." for the node at `code`, in the view; empty for
    /// the start.
    pub fn cw_tree_branch(&self, code: Code) -> String {
        let Some(t) = self.cw_tree_live() else {
            return String::new();
        };
        let Some(parent) = code.parent() else {
            return String::new();
        };
        let name = if parent == Code::EMPTY {
            self.msg("cw-tree-name-start")
        } else {
            self.cw_tree_row_name(t, t.view(), parent, t.lesson.is_some())
        };
        let dah = code.is_dah(code.elements() - 1);
        let id = if dah {
            "cw-tree-branch-dah"
        } else {
            "cw-tree-branch-dit"
        };
        let line = self.msg_args(id, &args!["name" => name.as_str()]);
        // An empty parent is named by its code, which says which one,
        // when that fits 40 cells. Deeper (three nodes: HH, the empty node
        // of eight elements and SOS), by "empty": the item's own name
        // holds its whole code, and the parent's is that less one element.
        if name == self.msg("cw-tree-name-empty") {
            let by_code = fitted(self.msg_args(id, &args!["name" => code_words(parent)]));
            if by_code.chars().count() <= LINE_CELLS {
                return by_code;
            }
        }
        line
    }

    /// A move from a frontend's drawing. Does nothing when the tree is not
    /// the list shown.
    pub fn cw_tree_do(&mut self, m: CwTreeMove) -> Vec<Effect> {
        self.entry(|app| {
            if app.cw_tree_live().is_none() {
                return vec![Effect::Redraw];
            }
            app.cw_tree_move(m)
        })
    }

    /// The frontend's list rows are nodes a screen reader follows by
    /// itself: a change of place is then left to it while textweaver's own
    /// voice does not say its messages. Off by default.
    pub fn set_cw_tree_rows_read(&mut self, on: bool) {
        self.cw_tree_rows_read = on;
    }

    /// The frontend draws the tree and sizes its drawing by keys and
    /// buttons ([`App::cw_tree_size`]): the tree's opening names those
    /// keys. Off by default, so the terminal reader's tree is unchanged.
    pub fn set_cw_tree_sizes(&mut self, on: bool) {
        self.cw_tree_sizes = on;
    }

    /// A change of the drawing's size from the frontend: a zoom step, the
    /// whole tree, or a switch between the whole tree and following the
    /// place. `fit` is what the drawing has in view at the whole-tree size.
    /// The setting it names is changed and saved, and the change is said,
    /// meaning first. Does nothing when the tree is not the list shown.
    pub fn cw_tree_size(&mut self, op: CwTreeSize, fit: CwTreeFit) -> Vec<Effect> {
        self.entry(|app| {
            if app.cw_tree_live().is_none() {
                return vec![Effect::Redraw];
            }
            let cw = &app.settings.speech.cw;
            let (view, zoom, said) = tree_size(cw.tree_view, cw.tree_zoom, op, fit);
            let msg = match said {
                SizeSaid::Whole if fit.fits => app.msg("cw-tree-size-whole"),
                SizeSaid::Whole => app.msg("cw-tree-size-whole-scrolls"),
                SizeSaid::Follow => app.msg_args("cw-tree-size-follow", &args!["percent" => zoom]),
                SizeSaid::FollowLargest => {
                    app.msg_args("cw-tree-size-follow-largest", &args!["percent" => zoom])
                }
                SizeSaid::FollowSmallest => {
                    app.msg_args("cw-tree-size-follow-smallest", &args!["percent" => zoom])
                }
                SizeSaid::Zoom => app.msg_args("cw-tree-size-zoom", &args!["percent" => zoom]),
                SizeSaid::Largest => {
                    app.msg_args("cw-tree-size-largest", &args!["percent" => zoom])
                }
                SizeSaid::Smallest => {
                    app.msg_args("cw-tree-size-smallest", &args!["percent" => zoom])
                }
            };
            let cw = &mut app.settings.speech.cw;
            if cw.tree_view != view || cw.tree_zoom != zoom {
                cw.tree_view = view;
                cw.tree_zoom = zoom;
                app.settings_dirty = true;
            }
            // A result, as the text size keys say theirs, so the
            // announcement level governs it; assertive, so a held key says
            // only the latest.
            app.say_kind(
                &msg,
                Verbosity::Low,
                Priority::Assertive,
                Importance::Result,
            );
            vec![Effect::Redraw]
        })
    }

    /// The frontend's whole-tree drawing found it cannot fit, on opening
    /// or after a resize: says that it is at the smallest size and
    /// scrolls, once for each such change, at a size change's importance;
    /// polite, so the tree's opening is said first. Nothing unless the
    /// tree is the list shown and its view is the whole tree.
    pub fn cw_tree_whole_scrolls(&mut self) -> Vec<Effect> {
        self.entry(|app| {
            if app.cw_tree_live().is_none()
                || app.settings.speech.cw.tree_view != CwTreeViewMode::Whole
            {
                return Vec::new();
            }
            let msg = app.msg("cw-tree-size-whole-scrolls");
            app.say_kind(&msg, Verbosity::Low, Priority::Polite, Importance::Result);
            vec![Effect::Redraw]
        })
    }

    /// True while keying is on and a Control key is one of its keys: a
    /// Control chord then first keys an element.
    fn cw_tree_control_paddles(&self) -> bool {
        self.cw_keying_active() && self.cw_input.keys.map().is_some_and(|m| m.has_control())
    }

    /// Tests: what the tree asked to be sounded since it opened.
    #[doc(hidden)]
    pub fn cw_tree_sounded(&self) -> Vec<String> {
        self.cw_tree
            .as_ref()
            .map(|t| t.sounded.clone())
            .unwrap_or_default()
    }

    // ---- Inside the app core ----

    /// The state, while the list shown is the tree.
    fn cw_tree_live(&self) -> Option<&CwTreeState> {
        if self.list != Some(ListKind::CwTree) || self.list_model.is_none() {
            return None;
        }
        self.cw_tree.as_ref()
    }

    /// True while a screen reader reads the rows and textweaver's own
    /// voice does not say its messages.
    fn cw_tree_rows_read_now(&self) -> bool {
        self.cw_tree_rows_read && !self.speaks_messages()
    }

    /// True when row 1 as the frontend holds it already reads `line` and
    /// has the focus: showing the rows again changes nothing it reads.
    fn cw_tree_row1_unchanged(&self, line: &str) -> bool {
        self.list_model
            .as_ref()
            .is_some_and(|l| l.selected == ROW_PLACE && l.items.first().is_some_and(|r| r == line))
    }

    /// The tree command: opens the tree at the start.
    pub(crate) fn cw_tree_open(&mut self) -> Vec<Effect> {
        if self.cw_practice_running() {
            let msg = self.msg("cw-tree-practice-running");
            self.tell(&msg);
            return vec![Effect::Redraw];
        }
        if self.cw_keying_active() {
            // A change of place for keyed text: what waits is said first,
            // and a waiting Shift is dropped.
            self.cw_typing_end(Vec::new());
            self.cw_landed("");
        }
        let lesson = self.settings.speech.cw.tree_lesson_only.then(|| {
            let (l, chars) = self.cw_lesson_characters();
            (l, CodeTree::of(&chars))
        });
        let full = CodeTree::new();
        let opening = match &lesson {
            Some((l, t)) => self.msg_args(
                "cw-tree-open-lesson",
                &args!["lesson" => *l, "count" => t.filled()],
            ),
            None => self.msg_args("cw-tree-open", &args!["count" => full.filled()]),
        };
        let mut intro = format!(
            "{opening} {} {}",
            self.msg("cw-tree-keys-1"),
            self.msg("cw-tree-keys-2")
        );
        // A frontend that draws the tree sizes it by keys of the tree's own;
        // with a Control key as a paddle, a Control chord would first key.
        if self.cw_tree_sizes {
            intro = format!("{intro} {}", self.msg("cw-tree-keys-zoom"));
            if self.cw_tree_control_paddles() {
                intro = format!("{intro} {}", self.msg("cw-tree-keys-paddle"));
            }
        }
        self.cw_tree = Some(CwTreeState {
            full,
            lesson,
            at: Code::EMPTY,
            last: None,
            stale: None,
            keying_shown: self.cw_keying_active(),
            intro: intro.clone(),
            opened: None,
            waiting_engine: false,
            no_sound_said: false,
            sounded: Vec::new(),
            path: None,
            rest_unshown: false,
            closing: false,
        });
        self.cw_tree_engine_owed = false;
        // With no engine at all, "No tone for the tree." ends the opening:
        // a list says one message when it opens (the list contract).
        let intro = if self.cw_tree_engine_open() {
            let none = self.msg("cw-tree-no-sound");
            if let Some(t) = self.cw_tree.as_mut() {
                t.waiting_engine = false;
                t.no_sound_said = true;
                t.intro = format!("{intro} {none}");
            }
            format!("{intro} {none}")
        } else {
            intro
        };
        // Once a run, the opening also says what the tree is for and is
        // not; Help repeats the stored opening, without it (beta 7 learning
        // spec, B7).
        let intro = if std::mem::replace(&mut self.cw_practice.tree_map_said, true) {
            intro
        } else {
            format!("{intro} {}", self.msg("cw-tree-map"))
        };
        self.cw_keying_paths(true);
        self.list = Some(ListKind::CwTree);
        self.tell(&intro);
        self.cw_tree_show(ROW_PLACE)
    }

    /// With sound on: practice's engine is started when none is ready, and
    /// waited for at the ticks. True when there is no engine at all.
    fn cw_tree_engine_open(&mut self) -> bool {
        if !self.settings.speech.cw.tree_sound {
            return false;
        }
        let engine = self.cw_tree_engine();
        if engine == Engine::None {
            self.start_practice_engine();
        }
        let engine = self.cw_tree_engine();
        if let Some(t) = self.cw_tree.as_mut() {
            t.waiting_engine = engine != Engine::Ready;
        }
        engine == Engine::None
    }

    /// Practice's CW engine, as it stands. Practice keeps its engine to
    /// itself, so it is asked through the one call that answers: whether
    /// a sound could be sent now ([`App::cw_sound`], with nothing to
    /// send), then whether an engine is still starting. Nothing is sent:
    /// the empty send is stopped at once.
    fn cw_tree_engine(&mut self) -> Engine {
        if self.speech.backend_id() == CW {
            return Engine::Ready;
        }
        let could = self.cw_sound("", "");
        self.stop_practice_sending();
        match (could, self.cw_practice_pending()) {
            (false, _) => Engine::None,
            (true, true) => Engine::Starting,
            (true, false) => Engine::Ready,
        }
    }

    /// "No tone for the tree. Words only.", once.
    fn cw_tree_no_sound(&mut self) {
        let Some(t) = self.cw_tree.as_mut() else {
            return;
        };
        t.waiting_engine = false;
        if std::mem::replace(&mut t.no_sound_said, true) {
            return;
        }
        let msg = self.msg("cw-tree-no-sound");
        self.tell(&msg);
    }

    /// The six rows, shown again with the focus on `row`.
    fn cw_tree_show(&mut self, row: usize) -> Vec<Effect> {
        let Some(items) = self.cw_tree_rows() else {
            return vec![Effect::Redraw];
        };
        let keying = self.cw_keying_active();
        if let Some(t) = self.cw_tree.as_mut() {
            t.keying_shown = keying;
            t.stale = None;
            t.rest_unshown = false;
        }
        self.list = Some(ListKind::CwTree);
        self.pending_list_focus = Some(row);
        vec![Effect::ShowList {
            title: self.msg("cw-tree-title"),
            items,
        }]
    }

    /// The six rows, meaning first.
    fn cw_tree_rows(&self) -> Option<Vec<String>> {
        let t = self.cw_tree.as_ref()?;
        let (walked, lesson) = t.walked();
        let place = self.cw_tree_place_line(t);
        let node = walked.node(t.at);
        let child = |dah: bool| {
            let (id_some, id_none) = if dah {
                ("cw-tree-row-dah", "cw-tree-row-no-dah")
            } else {
                ("cw-tree-row-dit", "cw-tree-row-no-dit")
            };
            let next = node.and_then(|n| if dah { n.dah } else { n.dit });
            match next {
                Some(i) => {
                    let name = self.cw_tree_row_name(t, walked, walked.nodes()[i].code, lesson);
                    self.msg_args(id_some, &args!["name" => name])
                }
                None => self.msg(id_none),
            }
        };
        let dit = child(false);
        let dah = child(true);
        let back = match t.at.parent() {
            None => self.msg("cw-tree-row-no-back"),
            Some(p) if p == Code::EMPTY => self.msg_args(
                "cw-tree-row-back",
                &args!["name" => self.msg("cw-tree-name-start")],
            ),
            Some(p) => {
                let name = self.cw_tree_row_name(t, walked, p, lesson);
                self.msg_args("cw-tree-row-back", &args!["name" => name])
            }
        };
        let view = match &t.lesson {
            Some((l, lt)) => self.msg_args(
                "cw-tree-row-lesson",
                &args!["lesson" => *l, "count" => lt.filled()],
            ),
            None => self.msg_args("cw-tree-row-all", &args!["count" => t.full.filled()]),
        };
        let keying = self.msg(if self.cw_keying_active() {
            "cw-tree-row-keying-on"
        } else {
            "cw-tree-row-keying-off"
        });
        Some(vec![place, dit, dah, back, view, keying])
    }

    /// Row 1: the start's line, the node's line, or a path that is no
    /// code.
    fn cw_tree_place_line(&self, t: &CwTreeState) -> String {
        if t.at == Code::EMPTY {
            return self.cw_tree_start_line(t);
        }
        let (walked, lesson) = t.walked();
        if walked.node(t.at).is_some() {
            return self.cw_tree_node_line(t, t.at, lesson);
        }
        self.cw_tree_not_code(t.at)
    }

    /// "Start. No code yet." or "Start. Last keyed: K."
    fn cw_tree_start_line(&self, t: &CwTreeState) -> String {
        let name = match t.last {
            None => return self.msg("cw-tree-start"),
            Some(LastKeyed::Node(c)) => self.cw_tree_row_name(t, &t.full, c, false),
            Some(LastKeyed::Editing(e)) => self.cw_code_name(e),
            Some(LastKeyed::NotCode) => self.msg("cw-tree-name-not-code"),
        };
        fitted(self.msg_args("cw-tree-start-last", &args!["name" => name]))
    }

    /// "Not a code. dit dit dah dit dah." or, past seven elements, "Not a
    /// code. 12 elements."
    fn cw_tree_not_code(&self, code: Code) -> String {
        if code.elements() > WORDS_MAX {
            return self.msg_args("cw-tree-not-code-long", &args!["count" => code.elements()]);
        }
        fitted(self.msg_args("cw-tree-not-code", &args!["code" => code_words(code)]))
    }

    /// A node's line: in the view when `lesson` (a node on the way whose
    /// character is not in the lesson is "Not in this lesson."), else in
    /// the whole tree.
    fn cw_tree_node_line(&self, t: &CwTreeState, code: Code, lesson: bool) -> String {
        let tree = if lesson { t.view() } else { &t.full };
        let words = code_words(code);
        let line = match tree.node(code) {
            Some(n) if !n.entries.is_empty() => {
                let name = self.cw_tree_entries_name(&n.entries);
                self.msg_args("cw-tree-node", &args!["name" => name, "code" => words])
            }
            _ if lesson && t.full.node(code).is_some_and(|n| !n.entries.is_empty()) => {
                self.msg_args("cw-tree-later", &args!["code" => words])
            }
            _ => self.msg_args("cw-tree-empty", &args!["code" => words]),
        };
        fitted(line)
    }

    /// A node's name in a row: its entries, "empty", or "not in this
    /// lesson".
    fn cw_tree_row_name(
        &self,
        t: &CwTreeState,
        tree: &CodeTree,
        code: Code,
        lesson: bool,
    ) -> String {
        match tree.node(code) {
            Some(n) if !n.entries.is_empty() => self.cw_tree_entries_name(&n.entries),
            _ if lesson && t.full.node(code).is_some_and(|n| !n.entries.is_empty()) => {
                self.msg("cw-tree-name-later")
            }
            _ => self.msg("cw-tree-name-empty"),
        }
    }

    /// Every entry of a node, joined with "or": "plus or AR".
    fn cw_tree_entries_name(&self, entries: &[Symbol]) -> String {
        let mut names = entries.iter().map(|s| self.cw_tree_symbol_name(*s));
        let first = names.next().unwrap_or_default();
        names.fold(first, |a, b| {
            self.msg_args("cw-tree-or", &args!["a" => a, "b" => b])
        })
    }

    /// A symbol's name: a prosign by its letters, a character as
    /// [`App::cw_tree_char_name`] names it.
    fn cw_tree_symbol_name(&self, s: Symbol) -> String {
        match s {
            Symbol::Char(c) => self.cw_tree_char_name(c),
            Symbol::Prosign(p) => p.to_owned(),
        }
    }

    /// A character's name in the tree: a letter or a figure as itself, a
    /// letter as a capital; each punctuation mark by its name in words,
    /// with two shorter names of the tree's own so a line fits
    /// ("exclamation", "dollar"). The other marks are named as practice
    /// names them, from the same messages.
    pub(crate) fn cw_tree_char_name(&self, c: char) -> String {
        match c {
            '!' => self.msg("cw-tree-name-exclamation"),
            '$' => self.msg("cw-tree-name-dollar"),
            c if c.is_alphanumeric() => c.to_uppercase().collect(),
            c => self.char_name(c),
        }
    }

    /// A list key while the list shown is the tree; `None` for the keys
    /// the list's own rule keeps: Up, Down, Page Up, Page Down, End,
    /// Escape, and the Help and Say Status keys.
    pub(crate) fn cw_tree_list_key(&mut self, key: ListKey) -> Option<Vec<Effect>> {
        self.cw_tree_live()?;
        let m = match key {
            ListKey::Up
            | ListKey::Down
            | ListKey::PageUp
            | ListKey::PageDown
            | ListKey::End
            | ListKey::Escape => return None,
            ListKey::Introduce | ListKey::Details => {
                // The introduction is the opening message as stored, kept
                // even when the list was shown again after a Choose, and
                // without the once-a-run sentence the first opening said
                // (B7): the stored one, not the one the list remembered.
                self.list_intro = self.cw_tree.as_ref().map(|t| t.intro.clone());
                return None;
            }
            ListKey::Char('[') => CwTreeMove::Dit,
            ListKey::Char(']') => CwTreeMove::Dah,
            ListKey::Char(' ') => CwTreeMove::Again,
            ListKey::Char(c) if !c.is_control() => CwTreeMove::Find(c),
            ListKey::Left | ListKey::Backspace => CwTreeMove::Back,
            // Home is also the list's first row: its place is said first,
            // as in every list.
            ListKey::Home => return Some(self.cw_tree_move_placed(CwTreeMove::Start, true)),
            ListKey::Enter => {
                let row = self.list_model.as_ref().map_or(0, |l| l.selected);
                return Some(self.cw_tree_row(row));
            }
            ListKey::Char(_)
            | ListKey::Right
            | ListKey::Delete
            | ListKey::Rename
            | ListKey::ChooseHere
            | ListKey::Sort
            | ListKey::ShowAll => return Some(vec![Effect::Redraw]),
        };
        Some(self.cw_tree_move(m))
    }

    /// Row `n` chosen, as Enter on it; the list is shown again, so it
    /// stays open.
    pub(crate) fn cw_tree_choose(&mut self, n: usize) -> Vec<Effect> {
        self.list = Some(ListKind::CwTree);
        if self.cw_tree.is_none() {
            return vec![Effect::Redraw];
        }
        self.cw_tree_row(n)
    }

    /// Enter on row `n`.
    fn cw_tree_row(&mut self, n: usize) -> Vec<Effect> {
        match n {
            ROW_DIT => self.cw_tree_move(CwTreeMove::Dit),
            ROW_DAH => self.cw_tree_move(CwTreeMove::Dah),
            ROW_BACK => self.cw_tree_move(CwTreeMove::Back),
            ROW_VIEW => self.cw_tree_view_switch(),
            ROW_KEYING => {
                // The keying command, with everything it says; the row
                // then reads the new state.
                let _ = self.cw_keying_toggle();
                self.list_reshow_quiet = true;
                self.cw_tree_show(ROW_KEYING)
            }
            _ => self.cw_tree_move(CwTreeMove::Again),
        }
    }

    /// Row 5: the lesson view on or off, said in both modes; the place
    /// goes to the start and the focus stays on the row.
    fn cw_tree_view_switch(&mut self) -> Vec<Effect> {
        let on = !self.settings.speech.cw.tree_lesson_only;
        self.settings.speech.cw.tree_lesson_only = on;
        self.settings_dirty = true;
        let total = self.practice_order().lessons();
        let lesson = on.then(|| {
            let (l, chars) = self.cw_lesson_characters();
            (l, CodeTree::of(&chars))
        });
        let msg = match &lesson {
            Some((l, t)) => self.msg_args(
                "cw-tree-lesson",
                &args!["lesson" => *l, "total" => total, "count" => t.filled()],
            ),
            None => {
                let count = self.cw_tree.as_ref().map_or(0, |t| t.full.filled());
                self.msg_args("cw-tree-all", &args!["count" => count])
            }
        };
        if let Some(t) = self.cw_tree.as_mut() {
            t.lesson = lesson;
            t.at = Code::EMPTY;
        }
        self.tell(&msg);
        self.list_reshow_quiet = true;
        self.cw_tree_show(ROW_VIEW)
    }

    /// A move by a key, a click or finding: said (or left to the screen
    /// reader), sounded, and the rows shown again focused on row 1.
    pub(crate) fn cw_tree_move(&mut self, m: CwTreeMove) -> Vec<Effect> {
        self.cw_tree_move_placed(m, false)
    }

    /// A move; with `placed`, the line said starts with row 1's place in
    /// the list ("1 of 6, Start. No code yet.").
    fn cw_tree_move_placed(&mut self, m: CwTreeMove, placed: bool) -> Vec<Effect> {
        let Some(t) = self.cw_tree.as_ref() else {
            return vec![Effect::Redraw];
        };
        let at = t.at;
        let (walked, _) = t.walked();
        let target = match m {
            CwTreeMove::Dit | CwTreeMove::Dah => {
                let dah = m == CwTreeMove::Dah;
                let next = walked
                    .node(at)
                    .and_then(|n| if dah { n.dah } else { n.dit })
                    .map(|i| walked.nodes()[i].code);
                match next {
                    Some(c) => c,
                    None => {
                        let id = if dah {
                            "cw-tree-no-dah"
                        } else {
                            "cw-tree-no-dit"
                        };
                        let msg = self.msg(id);
                        self.announce(&msg, Priority::Assertive);
                        return vec![Effect::Redraw];
                    }
                }
            }
            CwTreeMove::Back => match at.parent() {
                Some(p) => p,
                None => {
                    let msg = self.msg("cw-tree-at-start");
                    self.announce(&msg, Priority::Assertive);
                    return vec![Effect::Redraw];
                }
            },
            CwTreeMove::Start => Code::EMPTY,
            CwTreeMove::To(c) => {
                if t.view().node(c).is_none() && t.full.node(c).is_none() {
                    return vec![Effect::Redraw];
                }
                c
            }
            CwTreeMove::Find(c) => match find(c) {
                None => {
                    let msg = self.msg_args(
                        "cw-tree-no-code",
                        &args!["char" => crate::text_util::char_name_text(self.cat(), c)],
                    );
                    self.announce(&msg, Priority::Assertive);
                    return vec![Effect::Redraw];
                }
                Some(code) => {
                    let shown = t.view().node(code).is_some_and(|n| !n.entries.is_empty());
                    if t.lesson.is_some() && !shown {
                        let sent = textweaver_cw::sent_as(c).unwrap_or(c);
                        let name = self.cw_tree_char_name(sent);
                        let msg = self.msg_args("cw-tree-find-later", &args!["name" => name]);
                        self.announce(&msg, Priority::Assertive);
                        return vec![Effect::Redraw];
                    }
                    code
                }
            },
            CwTreeMove::Again => {
                let line = self.cw_tree_place_line(t);
                self.announce(&line, Priority::Assertive);
                return vec![Effect::Redraw];
            }
        };
        if let Some(t) = self.cw_tree.as_mut() {
            t.at = target;
        }
        let line = self
            .cw_tree
            .as_ref()
            .map(|t| self.cw_tree_place_line(t))
            .unwrap_or_default();
        // With the rows read by a screen reader, a change that leaves row
        // 1 as it is, with the focus on it, is heard from no one: the app
        // core says it then too.
        if !self.cw_tree_rows_read_now() || self.cw_tree_row1_unchanged(&line) {
            let said = if placed {
                let at = |item: &str| {
                    fitted(self.msg_args(
                        "listmodel-item-position",
                        &args!["item" => item, "k" => ROW_PLACE + 1, "n" => ROWS],
                    ))
                };
                let full = at(&line);
                if full.chars().count() <= LINE_CELLS {
                    full
                } else {
                    // Within 40 cells: the place and the line's first
                    // sentence ("1 of 6, Start."); row 1 holds the rest.
                    let first = line
                        .split_inclusive(". ")
                        .next()
                        .unwrap_or(&line)
                        .trim_end();
                    at(first)
                }
            } else {
                line.clone()
            };
            self.announce(&said, Priority::Assertive);
            self.list_reshow_quiet = true;
        }
        self.cw_tree_sound(target, &line);
        self.cw_tree_show(ROW_PLACE)
    }

    /// With `tree_sound` on and an engine ready, sends the first entry of
    /// the node at `code` after `line`; a new move stops the one before.
    fn cw_tree_sound(&mut self, code: Code, line: &str) {
        if !self.settings.speech.cw.tree_sound {
            return;
        }
        let Some(t) = self.cw_tree.as_ref() else {
            return;
        };
        if t.waiting_engine || t.no_sound_said {
            // Said and not sounded until the engine arrives.
            return;
        }
        let Some(first) = t
            .walked()
            .0
            .node(code)
            .and_then(|n| n.entries.first().copied())
        else {
            self.stop_practice_sending();
            return;
        };
        let text = match first {
            Symbol::Char(c) => c.to_string(),
            Symbol::Prosign(_) => first.label(),
        };
        if self.cw_sound(&text, line) {
            if let Some(t) = self.cw_tree.as_mut() {
                t.sounded.push(text);
            }
        } else {
            self.cw_tree_no_sound();
        }
    }

    /// A decoded value from the Morse key. True when the tree is live and
    /// took it: it then moves the tree and is said, and goes no further.
    pub(crate) fn cw_tree_keyed(&mut self, decoded: &Decoded) -> bool {
        if self.cw_tree_live().is_none() {
            return self.cw_tree_keyed_closing(decoded);
        }
        let Decoded::Char(keyed) = *decoded else {
            // A word space carries no character.
            return true;
        };
        let (last, said, always) = self.cw_tree_keyed_line(keyed);
        self.cw_tree_rest(last, &said, always);
        true
    }

    /// The tree's list closed while a character was being keyed in it:
    /// that character is said as what was keyed, once, and goes nowhere
    /// else (never typed, never a command). Then the tree lets go.
    fn cw_tree_keyed_closing(&mut self, decoded: &Decoded) -> bool {
        let under_way = self
            .cw_tree
            .as_ref()
            .is_some_and(|t| t.closing || t.path.is_some());
        if !under_way {
            return false;
        }
        if let Decoded::Char(keyed) = *decoded {
            let (_, said, _) = self.cw_tree_keyed_line(keyed);
            self.announce(&said, Priority::Assertive);
        }
        self.cw_tree_let_go();
        true
    }

    /// What a keyed value reached, the line that says it, and whether it
    /// is said even when a screen reader reads the rows.
    fn cw_tree_keyed_line(&self, keyed: Keyed) -> (LastKeyed, String, bool) {
        let reached = match keyed {
            Keyed::Text(text) => {
                let inner = text.strip_prefix('<').and_then(|s| s.strip_suffix('>'));
                match inner {
                    Some(name) => textweaver_cw::prosign(name).and_then(Code::parse),
                    None => text.chars().next().and_then(find),
                }
            }
            Keyed::Paragraph => textweaver_cw::prosign("BT").and_then(Code::parse),
            Keyed::Error => textweaver_cw::prosign("HH").and_then(Code::parse),
            Keyed::Unknown(code) => {
                if let Some(e) = self.cw_editing_code(code) {
                    let name = self.cw_code_name(e);
                    let msg = self.msg_args("cw-typing-code-unused", &args!["name" => name]);
                    return (LastKeyed::Editing(e), msg, true);
                }
                let node = self.cw_tree.as_ref().and_then(|t| t.full.node(code));
                if node.is_none() {
                    return (LastKeyed::NotCode, self.cw_tree_not_code(code), true);
                }
                Some(code)
            }
        };
        match reached {
            Some(code) => {
                let line = self
                    .cw_tree
                    .as_ref()
                    .map(|t| self.cw_tree_node_line(t, code, false))
                    .unwrap_or_default();
                (LastKeyed::Node(code), line, false)
            }
            // Not in the table: never given by the decoder, said all the
            // same, so nothing keyed is lost.
            None => (LastKeyed::NotCode, self.msg("cw-tree-name-not-code"), true),
        }
    }

    /// The rest: `last` is remembered, the place goes to the start, and
    /// `said` is said: always when `always`, else only by the app core's
    /// voice. When keying has just turned off, politely, so "CW keying
    /// off." follows it, and in both modes.
    fn cw_tree_rest(&mut self, last: LastKeyed, said: &str, always: bool) {
        let ending = !self.cw_keying_active();
        let mut again = false;
        if let Some(t) = self.cw_tree.as_mut() {
            t.last = Some(last);
            t.at = Code::EMPTY;
            t.stale = Some(ROW_PLACE);
            t.path = None;
            again = std::mem::replace(&mut t.rest_unshown, true);
        }
        // With the rows read by a screen reader, a rest that leaves row 1
        // as it reads (the same character keyed again), or a second rest
        // before the rows are shown, would be heard from no one.
        let row1 = self
            .cw_tree
            .as_ref()
            .map(|t| self.cw_tree_place_line(t))
            .unwrap_or_default();
        let app_says = !self.cw_tree_rows_read_now() || again || self.cw_tree_row1_unchanged(&row1);
        if ending {
            self.tell(said);
            self.wake.wake();
        } else if always || app_says {
            self.announce(said, Priority::Assertive);
        }
    }

    /// The tree is gone: its state is dropped, keying stops sending paths,
    /// and practice's engine is let go unless a round uses it; one still
    /// starting is let go when it comes.
    fn cw_tree_let_go(&mut self) {
        self.cw_tree = None;
        self.cw_keying_paths(false);
        if !self.cw_practice_running() {
            self.stop_practice_sending();
            self.release_practice_engine();
            self.cw_tree_engine_owed = self.cw_practice_pending();
        }
    }

    /// The path so far, from the keying thread; `None` when it ended. Each
    /// new path is the place, and its step is said in one word when no
    /// sidetone sounds and the app core announces.
    pub(crate) fn cw_tree_path(&mut self, path: Option<Code>) {
        if self.cw_tree_live().is_none() {
            // Closing: the character under way ended with no value.
            if let Some(t) = self.cw_tree.as_mut() {
                t.path = path;
                if path.is_none() && t.closing {
                    self.cw_tree_let_go();
                }
            }
            return;
        }
        let Some(t) = self.cw_tree.as_mut() else {
            return;
        };
        let before = std::mem::replace(&mut t.path, path);
        let Some(p) = path else {
            return;
        };
        if before == Some(p) {
            return;
        }
        // Past the tree's depth (eight dits and more are shown at HH) the
        // place stays where it is, but each step is still said.
        let place = CwTreeState::placed(p);
        if t.at != place {
            t.at = place;
            t.stale = Some(ROW_PLACE);
        }
        let shown = place == p;
        if (!self.cw_tree_rows_read_now() || !shown) && !self.cw_keying_has_sidetone() {
            let dah = p.is_dah(p.elements().saturating_sub(1));
            let msg = self.msg(if dah { "cw-tree-dah" } else { "cw-tree-dit" });
            self.announce(&msg, Priority::Assertive);
        }
    }

    /// The tick: drops a state whose list is gone, tells keying when to
    /// send paths, waits for practice's engine, keeps row 6 true, and
    /// shows the rows again when a keyed change left them stale.
    pub(crate) fn cw_tree_tick(&mut self, now: Instant) -> Vec<Effect> {
        if self.cw_tree_engine_owed && !self.cw_practice_pending() {
            // The engine that was starting when the tree closed has come
            // (or failed): the tree does not keep it.
            self.cw_tree_engine_owed = false;
            if !self.cw_practice_running() {
                self.release_practice_engine();
            }
        }
        let Some(t) = self.cw_tree.as_mut() else {
            return Vec::new();
        };
        if t.closing {
            // Keying turned off sends no more paths: nothing is under way.
            if !self.cw_keying_active() {
                self.cw_tree_let_go();
            }
            return Vec::new();
        }
        if self.list != Some(ListKind::CwTree) || self.list_model.is_none() {
            // The list closed or was replaced. A character under way is
            // still the tree's: it is kept until that character ends.
            if t.path.is_some() {
                t.closing = true;
                t.stale = None;
            } else {
                self.cw_tree_let_go();
            }
            return Vec::new();
        }
        self.cw_keying_paths(true);
        let waiting = self.cw_tree.as_ref().is_some_and(|t| t.waiting_engine);
        if waiting {
            let opened = self
                .cw_tree
                .as_mut()
                .map_or(now, |t| *t.opened.get_or_insert(now));
            match self.cw_tree_engine() {
                Engine::Ready => {
                    if let Some(t) = self.cw_tree.as_mut() {
                        t.waiting_engine = false;
                    }
                }
                Engine::None => self.cw_tree_no_sound(),
                Engine::Starting if now.saturating_duration_since(opened) >= ENGINE_WAIT => {
                    self.cw_tree_no_sound();
                }
                Engine::Starting => {}
            }
        }
        let keying = self.cw_keying_active();
        let Some(t) = self.cw_tree.as_ref() else {
            return Vec::new();
        };
        let row = match t.stale {
            Some(row) => row,
            None if t.keying_shown != keying => {
                // Keying turned on or off by its own key: row 6 follows,
                // the focus where it is.
                self.list_reshow_quiet = true;
                self.list_model.as_ref().map_or(ROW_PLACE, |l| l.selected)
            }
            None => return Vec::new(),
        };
        if t.stale.is_some() && !self.cw_tree_rows_read_now() {
            self.list_reshow_quiet = true;
        }
        self.cw_tree_show(row)
    }
}

//! The event loop's input with Morse keying (the terminal reader review's
//! M1 and S3): a stand-in for the console and crossterm records every
//! call, so the loop can be compared with the loop as it was, and an
//! event left in crossterm's own queue while the console is empty is
//! shown to be read at once. The terminal's record of what keying turned
//! on is put back through a writer, never the real terminal.

use std::collections::VecDeque;
use std::io;
use std::time::{Duration, Instant};

use ratatui::crossterm::event::{
    Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use textweaver_app::cw_source::{Input, Releases};
use textweaver_app::keymap::ActionId;
use textweaver_app::store::{DocKey, Settings};
use textweaver_app::testing::{morse_features_on, recording_service};
use textweaver_app::text::Document;
use textweaver_app::theme::ColorSupport;
use textweaver_app::{App, AppConfig, Command, Mode};
use textweaver_tui::cw_terminal::{
    TermCan, TermState, TermStep, apply, apply_recorded, recorded, restore_with, sequence,
};
use textweaver_tui::physical::PeekedKey;
use textweaver_tui::{EventSource, InputState, Tui, input_pass};

/// One call the loop made on its input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Call {
    Peek(Duration),
    Poll(Duration),
    Read,
}

/// The console and crossterm's own queue. On Windows (`console`) the loop
/// waits on the console, which holds only what crossterm has not taken;
/// a poll moves one event from the console into crossterm's queue.
struct StandIn {
    console: bool,
    waiting: VecDeque<Event>,
    queue: VecDeque<Event>,
    calls: Vec<Call>,
    clock: Instant,
    /// The key-downs a peek finds while the console holds anything.
    peeked: Vec<PeekedKey>,
}

impl StandIn {
    fn new(console: bool, events: impl IntoIterator<Item = Event>) -> Self {
        StandIn {
            console,
            waiting: events.into_iter().collect(),
            queue: VecDeque::new(),
            calls: Vec::new(),
            clock: Instant::now(),
            peeked: Vec::new(),
        }
    }
}

impl EventSource for StandIn {
    fn peek_console(&mut self, wait: Duration) -> Option<(bool, Vec<PeekedKey>)> {
        self.calls.push(Call::Peek(wait));
        // The console is empty: the wait times out.
        self.console.then(|| {
            let any = !self.waiting.is_empty();
            (any, if any { self.peeked.clone() } else { Vec::new() })
        })
    }

    fn poll(&mut self, wait: Duration) -> io::Result<bool> {
        self.calls.push(Call::Poll(wait));
        if !self.queue.is_empty() {
            return Ok(true);
        }
        match self.waiting.pop_front() {
            Some(e) => {
                self.queue.push_back(e);
                Ok(true)
            }
            None => Ok(false),
        }
    }

    fn read(&mut self) -> io::Result<Event> {
        self.calls.push(Call::Read);
        self.queue
            .pop_front()
            .or_else(|| self.waiting.pop_front())
            .ok_or_else(|| io::Error::other("a read with nothing waiting would block"))
    }

    fn now(&mut self) -> Instant {
        // Each read is 2 ms after the one before.
        self.clock += Duration::from_millis(2);
        self.clock
    }
}

/// The loop's input as it was before Morse keying, kept here to compare.
fn pass_as_before(tui: &mut Tui, src: &mut StandIn, wait: Duration) -> io::Result<bool> {
    let ready = match src.peek_console(wait) {
        Some((ready, keys)) => {
            tui.digit_keys_mut().set_pending(keys);
            ready && src.poll(Duration::ZERO)?
        }
        None => src.poll(wait)?,
    };
    if ready {
        let ev = src.read()?;
        tui.handle_event(&ev);
    }
    Ok(ready)
}

/// A reader with Morse code features on, keying stepped, told `can`.
fn reader(can: TermCan) -> Tui {
    let (speech, _log) = recording_service().unwrap();
    let mut settings = Settings::default();
    morse_features_on(&mut settings);
    let mut app = App::new(AppConfig {
        speech,
        backend_name: "test-recording".into(),
        settings,
        ..AppConfig::for_tests()
    });
    app.open_document(
        Document::from_plain_text("Log:\n"),
        DocKey::untitled(1),
        "T".into(),
    );
    app.cw_keying_stepped();
    let mut tui = Tui::with_color_support(app, ColorSupport::TrueColor);
    tui.set_term_can(can);
    tui.dispatch(Command::Action(ActionId::ToggleEditMode));
    assert_eq!(tui.app().mode(), Mode::Edit);
    tui
}

fn key(c: char, kind: KeyEventKind) -> Event {
    Event::Key(KeyEvent::new_with_kind(
        KeyCode::Char(c),
        KeyModifiers::NONE,
        kind,
    ))
}

fn text(tui: &Tui) -> String {
    tui.app()
        .edit_session()
        .unwrap()
        .editor()
        .unwrap()
        .text()
        .to_string()
}

fn closed(tui: &Tui) -> Vec<Input> {
    [Input::Dit, Input::Dah, Input::Straight]
        .into_iter()
        .filter(|i| tui.app().cw_contact_closed(*i))
        .collect()
}

fn mouse(kind: MouseEventKind) -> Event {
    Event::Mouse(MouseEvent {
        kind,
        column: 2,
        row: 2,
        modifiers: KeyModifiers::NONE,
    })
}

/// The bracket keys (the default Morse keys) pressed and let go, with
/// their releases, a letter, focus going and coming, a click and a
/// paste: what a user does with keying off.
fn typing() -> Vec<Event> {
    vec![
        key('[', KeyEventKind::Press),
        key('[', KeyEventKind::Release),
        key('a', KeyEventKind::Press),
        key(']', KeyEventKind::Press),
        key('a', KeyEventKind::Release),
        key(']', KeyEventKind::Release),
        Event::FocusLost,
        Event::FocusGained,
        mouse(MouseEventKind::Down(MouseButton::Left)),
        mouse(MouseEventKind::Up(MouseButton::Left)),
        Event::Paste("xy".into()),
        Event::Resize(80, 24),
    ]
}

const WAIT: Duration = Duration::from_millis(250);

#[test]
fn with_keying_off_the_loop_makes_the_same_calls_as_before() {
    for console in [true, false] {
        let mut before = reader(TermCan::CONSOLE);
        let mut now = reader(TermCan::CONSOLE);
        let mut old = StandIn::new(console, typing());
        let mut new = StandIn::new(console, typing());
        let mut state = InputState::default();
        // Every event, then three passes that find nothing.
        for _ in 0..typing().len() + 3 {
            let a = pass_as_before(&mut before, &mut old, WAIT).unwrap();
            let b = input_pass(&mut now, &mut new, WAIT, &mut state).unwrap();
            assert_eq!(a, b, "console {console}");
        }
        assert_eq!(new.calls, old.calls, "console {console}");
        // One poll and one read per event, and nothing more.
        let polls = new
            .calls
            .iter()
            .filter(|c| **c == Call::Poll(Duration::ZERO))
            .count();
        if console {
            assert_eq!(polls, typing().len());
        }
        // What the loop before keying made of these events, read from
        // that commit's handler: the keys and the paste type, focus and
        // the mouse change nothing.
        assert_eq!(text(&now), "[a]xyLog:\n", "console {console}");
        assert_eq!(text(&before), "[a]xyLog:\n");
        assert!(closed(&now).is_empty());
    }
}

#[test]
fn with_keying_off_the_digit_row_peek_is_used_as_before() {
    // The console names the key that typed é the 3 key, so it is the
    // heading level 3 key, not the 2 that the typed character alone
    // would give on AZERTY.
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("h.md");
    std::fs::write(&file, "# One\n\nA.\n\n## Two\n\nB.\n\n### Three\n\nC.\n").unwrap();
    let open = || {
        let (speech, _log) = recording_service().unwrap();
        let mut app = App::new(AppConfig {
            speech,
            backend_name: "test-recording".into(),
            ..AppConfig::for_tests()
        });
        app.open(&file).unwrap();
        let mut tui = Tui::with_color_support(app, ColorSupport::TrueColor);
        tui.set_term_can(TermCan::CONSOLE);
        tui
    };
    let peeked = PeekedKey {
        ch: 'é',
        digit: Some((3, false)),
    };
    let mut before = open();
    let mut now = open();
    let mut old = StandIn::new(true, [key('é', KeyEventKind::Press)]);
    let mut new = StandIn::new(true, [key('é', KeyEventKind::Press)]);
    old.peeked = vec![peeked];
    new.peeked = vec![peeked];
    let mut state = InputState::default();
    for _ in 0..2 {
        pass_as_before(&mut before, &mut old, WAIT).unwrap();
        input_pass(&mut now, &mut new, WAIT, &mut state).unwrap();
    }
    assert_eq!(new.calls, old.calls);
    assert!(
        before.app().status_text().contains("Three"),
        "{}",
        before.app().status_text()
    );
    assert_eq!(now.app().status_text(), before.app().status_text());
}

#[test]
fn an_event_left_in_crossterms_queue_is_read_at_once() {
    // Keying on, releases not yet proven, the Windows console: a press
    // and its release arrive together, as the Claude desktop app's
    // terminal panel sends them.
    let mut tui = reader(TermCan::CONSOLE);
    tui.dispatch(Command::Action(ActionId::CwKeying));
    assert_eq!(tui.key_releases(), Releases::Unproven);
    let mut src = StandIn::new(
        true,
        [
            key('[', KeyEventKind::Press),
            key('[', KeyEventKind::Release),
        ],
    );
    let mut state = InputState::default();
    assert!(input_pass(&mut tui, &mut src, WAIT, &mut state).unwrap());
    // The look-ahead moved the release into crossterm's queue: the
    // console is empty now, and the press is held.
    assert!(src.waiting.is_empty());
    assert_eq!(src.queue.len(), 1);
    assert!(closed(&tui).is_empty(), "a held press keys nothing yet");
    // The next pass reads it without waiting on the empty console.
    assert!(input_pass(&mut tui, &mut src, WAIT, &mut state).unwrap());
    assert_eq!(
        src.calls,
        [
            Call::Peek(WAIT),
            Call::Poll(Duration::ZERO),
            Call::Read,
            Call::Poll(Duration::ZERO),
            Call::Read,
        ]
    );
    assert!(src.queue.is_empty());
    // A pair: nothing keyed, nothing typed, and no false proof.
    assert!(closed(&tui).is_empty());
    assert_eq!(text(&tui), "Log:\n");
    assert_eq!(tui.key_releases(), Releases::Unproven);
    // Then a pass with nothing waiting waits on the console again.
    assert!(!input_pass(&mut tui, &mut src, WAIT, &mut state).unwrap());
    assert_eq!(src.calls.last(), Some(&Call::Peek(WAIT)));
}

#[test]
fn a_press_alone_keys_at_once_and_its_release_proves_the_terminal() {
    let mut tui = reader(TermCan::CONSOLE);
    tui.dispatch(Command::Action(ActionId::CwKeying));
    let mut src = StandIn::new(true, [key('[', KeyEventKind::Press)]);
    let mut state = InputState::default();
    assert!(input_pass(&mut tui, &mut src, WAIT, &mut state).unwrap());
    // Nothing waited behind the press: it keys at once.
    assert_eq!(closed(&tui), [Input::Dit]);
    // The release comes later, by itself: 100 ms on the stand-in's clock.
    src.clock += Duration::from_millis(98);
    src.waiting.push_back(key('[', KeyEventKind::Release));
    assert!(input_pass(&mut tui, &mut src, WAIT, &mut state).unwrap());
    assert!(closed(&tui).is_empty());
    assert_eq!(tui.key_releases(), Releases::Real);
    // Proven: no more look-ahead, so the loop is as it was.
    let calls = src.calls.len();
    src.waiting.push_back(key('[', KeyEventKind::Press));
    assert!(input_pass(&mut tui, &mut src, WAIT, &mut state).unwrap());
    assert_eq!(
        src.calls[calls..],
        [Call::Peek(WAIT), Call::Poll(Duration::ZERO), Call::Read]
    );
}

#[test]
fn a_letter_never_looks_ahead_with_keying_on() {
    let mut tui = reader(TermCan::CONSOLE);
    tui.dispatch(Command::Action(ActionId::CwKeying));
    let mut src = StandIn::new(
        true,
        [
            key('a', KeyEventKind::Press),
            key('a', KeyEventKind::Release),
        ],
    );
    let mut state = InputState::default();
    input_pass(&mut tui, &mut src, WAIT, &mut state).unwrap();
    assert_eq!(
        src.calls,
        [Call::Peek(WAIT), Call::Poll(Duration::ZERO), Call::Read]
    );
    assert!(text(&tui).contains('a'), "{:?}", text(&tui));
}

/// A failing poll after a good read: the event is still handled and the
/// loop goes on.
struct FailingLookAhead(StandIn);

impl EventSource for FailingLookAhead {
    fn peek_console(&mut self, wait: Duration) -> Option<(bool, Vec<PeekedKey>)> {
        self.0.peek_console(wait)
    }

    fn poll(&mut self, wait: Duration) -> io::Result<bool> {
        if self.0.calls.contains(&Call::Read) {
            self.0.calls.push(Call::Poll(wait));
            return Err(io::Error::other("the console went away"));
        }
        self.0.poll(wait)
    }

    fn read(&mut self) -> io::Result<Event> {
        self.0.read()
    }
}

#[test]
fn a_failed_look_ahead_does_not_end_the_run() {
    let mut tui = reader(TermCan::CONSOLE);
    tui.dispatch(Command::Action(ActionId::CwKeying));
    let mut src = FailingLookAhead(StandIn::new(true, [key('[', KeyEventKind::Press)]));
    let mut state = InputState::default();
    assert!(input_pass(&mut tui, &mut src, WAIT, &mut state).unwrap());
    // Taken as "nothing behind it": the press keys at once.
    assert_eq!(closed(&tui), [Input::Dit]);
}

#[test]
fn the_way_out_puts_back_the_record_once() {
    // The record is the process's own: this is the only test that
    // changes it, and it ends with it clear.
    let mut written = Vec::new();
    let mut write = |s: TermStep| apply(&mut written, s);
    restore_with(&mut write);
    assert!(written.is_empty(), "nothing on, nothing written");
    for step in [TermStep::FocusOn, TermStep::MouseOn, TermStep::PushKeyFlags] {
        apply_recorded(step, &mut |s| apply(&mut Vec::new(), s)).unwrap();
    }
    assert_eq!(
        recorded(),
        TermState {
            key_flags: true,
            mouse: true,
            focus: true
        }
    );
    // A failed step that turns something on is not recorded.
    apply_recorded(TermStep::PopKeyFlags, &mut |_| Ok(())).unwrap();
    let failed = apply_recorded(TermStep::PushKeyFlags, &mut |_| {
        Err(io::Error::other("unsupported"))
    });
    assert!(failed.is_err());
    assert!(!recorded().key_flags);
    apply_recorded(TermStep::PushKeyFlags, &mut |_| Ok(())).unwrap();
    // The way out and the panic hook call this: the three off sequences,
    // key flags first, written once.
    let mut written = Vec::new();
    restore_with(&mut |s| apply(&mut written, s));
    let expect: String = [
        TermStep::PopKeyFlags,
        TermStep::MouseOff,
        TermStep::FocusOff,
    ]
    .into_iter()
    .map(sequence)
    .collect();
    assert_eq!(String::from_utf8(written).unwrap(), expect);
    assert_eq!(recorded(), TermState::default());
    // A second call, after the hook did it: nothing.
    let mut again = Vec::new();
    restore_with(&mut |s| apply(&mut again, s));
    assert!(again.is_empty());
    // A step that fails to turn something off still counts as off.
    apply_recorded(TermStep::MouseOn, &mut |_| Ok(())).unwrap();
    restore_with(&mut |_| Err(io::Error::other("the handle is invalid")));
    assert_eq!(recorded(), TermState::default());
}

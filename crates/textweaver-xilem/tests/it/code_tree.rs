//! The Morse code tree's dialog in the textweaver app (beta 7, plan task
//! 3.6): the rows, the legend, the drawing and Close, in the test harness.
//! The drawing is read as a screen reader reads it, from the accessibility
//! tree: each node a tree item with a name, a level and, where it has a
//! child, the expanded state. No speech, no audio, no window on screen.

use std::cell::Cell;
use std::fmt::Write as _;
use std::path::Path;
use std::rc::Rc;
use std::time::{Duration, Instant};

use masonry::accesskit::{Action, ActionRequest, Role, TreeId};
use masonry::core::TextEvent;
use masonry::core::keyboard::{Key, KeyState, KeyboardEvent, NamedKey};
use masonry_testing::{TestHarness, TestHarnessParams};
use textweaver_app::a11y::LogAnnouncer;
use textweaver_app::cw_source::{CwFrontend, KeyMods, KeyName, KeyPhase, KeyVerdict};
use textweaver_app::keymap::ActionId;
use textweaver_app::store::CwKeyer;
use textweaver_app::testing::learning_tools_on;
use textweaver_app::{App, Code, Command, CwTreeMove, Effect, ListKey};
use textweaver_xilem::code_tree::{self, CODE_TREE, CodeTreeAction, Drawn, Ink, Shape};
use textweaver_xilem::dialog::ChoiceList;
use textweaver_xilem::gui::{self, DIALOG_CLOSE, LIST};
use textweaver_xilem::setup::{self, Options};
use textweaver_xilem::theme::{self, Palette};
use textweaver_xilem::widgets::Root;

const TITLE: &str = "Morse code tree";

fn app(home: &Path) -> App {
    let opts = Options {
        no_speech: true,
        home: Some(home.to_path_buf()),
        ..Options::default()
    };
    let mut app = setup::build_app(&opts, Box::new(LogAnnouncer::default())).0;
    let _ = app.update_settings(|s| {
        learning_tools_on(s);
        s.speech.cw.tree_sound = false;
    });
    app
}

fn window(app: &App, size: (u32, u32)) -> TestHarness<Root> {
    let p = Palette::galaxy();
    let tree = gui::build_tree(
        &p,
        Default::default(),
        Some(app),
        Rc::new(Cell::new(0)),
        Default::default(),
    );
    let mut params = TestHarnessParams::default();
    params.window_size = size.into();
    let mut h = TestHarness::create_with(theme::default_properties(&p), tree.root, params);
    gui::refresh_for_tests(app, &mut h);
    let _ = h.redraw();
    h
}

/// The tree opened in the app, and its dialog opened in a window.
fn opened(app: &mut App, size: (u32, u32)) -> TestHarness<Root> {
    let _ = app.dispatch(Command::Action(ActionId::CwTree));
    let m = app.list_model().expect("the tree is a list").clone();
    assert_eq!(m.title, TITLE);
    let mut h = window(app, size);
    let (modal, focus) =
        code_tree::card(&Palette::galaxy(), app, &m.title, m.items, m.selected).expect("a tree");
    let mut back = None;
    gui::open_dialog_in(&mut h, modal, focus, &mut back);
    let _ = h.redraw();
    h
}

/// The driver's `sync_list`, as the window runs it after a change: the
/// rows follow the app, then the drawing, by the same function the
/// driver calls ([`code_tree::follow`]).
fn sync(app: &App, h: &mut TestHarness<Root>) {
    let m = app.list_model().expect("still open");
    let (items, selected) = (m.items.clone(), m.selected);
    h.edit_widget(LIST, |mut l| ChoiceList::sync(&mut l, &items, selected));
    code_tree::follow(app, h);
    let _ = h.redraw();
}

/// The drawing's node in the accessibility tree.
fn drawing(h: &TestHarness<Root>) -> accesskit_consumer::NodeRef<'_> {
    h.access_node(h.get_widget(CODE_TREE).id())
        .expect("the drawing is in the tree")
}

/// One tree item as one line: name, level, expanded state, description,
/// position, selected. The level and the position are printed as UI
/// Automation reports them: the Windows adapter adds one to AccessKit's
/// zero-based level and position.
fn item_line(n: &accesskit_consumer::NodeRef<'_>) -> String {
    let mut line = format!("{:?} {:?}", n.role(), n.label().unwrap_or_default());
    if let Some(l) = n.level() {
        let _ = write!(line, " level {}", l + 1);
    }
    match (
        n.position_in_set(),
        n.size_of_set_from_container(&accesskit_consumer::common_filter),
    ) {
        (Some(p), Some(s)) => {
            let _ = write!(line, " {} of {s}", p + 1);
        }
        (Some(p), None) => {
            let _ = write!(line, " position {}", p + 1);
        }
        _ => {}
    }
    match n.data().is_expanded() {
        Some(true) => line.push_str(" expanded"),
        Some(false) => line.push_str(" collapsed"),
        None => {}
    }
    if let Some(d) = n.description() {
        let _ = write!(line, " description={d:?}");
    }
    if n.is_selected() == Some(true) {
        line.push_str(" selected");
    }
    line
}

/// The accessibility snapshot of the drawing, in the style of
/// `tree_snapshots.rs`: written with `TEXTWEAVER_UPDATE_SNAPSHOTS=1`.
fn compare(name: &str, fresh: &str) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("it")
        .join("snapshots")
        .join(format!("{name}.txt"));
    if std::env::var_os("TEXTWEAVER_UPDATE_SNAPSHOTS").is_some_and(|v| v == "1") {
        std::fs::write(&path, fresh).expect("the snapshot is writable");
        return;
    }
    let current = std::fs::read_to_string(&path)
        .unwrap_or_default()
        .replace("\r\n", "\n");
    assert_eq!(current, fresh, "the snapshot {name} differs");
}

fn key_event(key: Key) -> TextEvent {
    TextEvent::Keyboard(KeyboardEvent {
        state: KeyState::Down,
        key,
        ..Default::default()
    })
}

#[test]
fn every_node_is_a_tree_item_with_name_level_and_expanded_state() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app(dir.path());
    let mut h = opened(&mut app, (1100, 900));
    // Move to K, so the place is not the start.
    let _ = app.cw_tree_do(CwTreeMove::Find('k'));
    sync(&app, &mut h);
    let tree = drawing(&h);
    assert_eq!(tree.role(), Role::Tree);
    assert_eq!(tree.label().as_deref(), Some("Morse code tree, drawing"));
    let items: Vec<_> = tree.children().collect();
    assert_eq!(items.len(), 79, "every node, the start included");
    let model = textweaver_app::CodeTree::new();
    for (n, item) in model.nodes().iter().zip(&items) {
        assert_eq!(item.role(), Role::TreeItem);
        assert!(
            item.label().is_some_and(|l| !l.is_empty()),
            "{} has a name",
            n.code
        );
        // The level the adapter is handed: AccessKit's is zero-based, and
        // the Windows adapter reports it plus one (`level.checked_add(1)`
        // in accesskit_windows), so UI Automation's level is the start at
        // 1, E at 2, K at 4.
        assert_eq!(item.level(), Some(n.code.elements()), "{}", n.code);
        let expanded = item.data().is_expanded();
        if n.has_children() {
            assert_eq!(expanded, Some(true), "{} is expanded", n.code);
        } else {
            assert_eq!(expanded, None, "{} is a leaf", n.code);
        }
    }
    // The place is the selected item and the active descendant.
    let k = model.index(Code::parse("-.-").unwrap()).unwrap();
    assert_eq!(items[k].is_selected(), Some(true));
    assert_eq!(
        tree.active_descendant().and_then(|a| a.label()).as_deref(),
        Some("K. dah dit dah.")
    );
    let selected = items
        .iter()
        .filter(|i| i.is_selected() == Some(true))
        .count();
    assert_eq!(selected, 1);
    // The place among a node's children: the position is zero-based (the
    // Windows adapter adds one). Each item carries its own sibling count,
    // but the Windows adapter reads the size only from the item's
    // container (`size_of_set_from_container`), which here is the drawing
    // itself: one size for every item could not say "1 of 2" under one
    // node and "1 of 1" under another, so the drawing sets none and UI
    // Automation reports no size. The last value pins that down.
    let size = |c: &str| {
        let i = model.index(Code::parse(c).unwrap()).unwrap();
        (
            items[i].position_in_set(),
            items[i].size_of_set(),
            items[i].size_of_set_from_container(&accesskit_consumer::common_filter),
        )
    };
    assert_eq!(
        size("."),
        (Some(0), Some(2), None),
        "E, the start's dit child"
    );
    assert_eq!(
        size("-"),
        (Some(1), Some(2), None),
        "T, the start's dah child"
    );
    // Q's only child, Ñ: one of one.
    assert_eq!(size("--.--"), (Some(0), Some(1), None), "Ñ, an only child");
    // The snapshot: every item, one line each.
    let mut text = String::from(
        "The Morse code tree's drawing, as a screen reader finds it, with the place on K.\n\
         Written by tests/it/code_tree.rs; update with TEXTWEAVER_UPDATE_SNAPSHOTS=1.\n\n",
    );
    let _ = writeln!(
        text,
        "{:?} {:?}",
        tree.role(),
        tree.label().unwrap_or_default()
    );
    for item in &items {
        let _ = writeln!(text, "  - {}", item_line(item));
    }
    compare("code_tree_drawing", &text);
}

#[test]
fn a_keyed_path_reaches_the_open_dialog() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app(dir.path());
    // A straight key, stepped: each contact at its time, each tick a pass.
    // The keying speed's default is 12 since beta 7; this keys at 20.
    let _ = app.update_settings(|s| {
        s.speech.cw.keyer = CwKeyer::Straight;
        s.speech.cw.keying_wpm = textweaver_app::store::CwOrSame::Own(20);
    });
    app.cw_keying_stepped();
    app.set_cw_frontend(CwFrontend::app());
    let _ = app.dispatch(Command::Action(ActionId::CwKeying));
    assert!(app.cw_keying_active(), "keying is on");
    let mut h = opened(&mut app, (1100, 900));
    let t0 = Instant::now();
    let _ = app.tick(t0);
    // One dah, 180 milliseconds at 20 words per minute; the tick a unit
    // later hands the path to the app, before the character ends.
    let key = |app: &mut App, phase, at| {
        app.cw_key(Some(KeyName::CONTROL_LEFT), phase, KeyMods::default(), at)
    };
    let down = t0 + Duration::from_millis(100);
    let up = down + Duration::from_millis(180);
    assert_eq!(key(&mut app, KeyPhase::Press, down), KeyVerdict::Taken);
    assert_eq!(key(&mut app, KeyPhase::Release, up), KeyVerdict::Taken);
    let effects = app.tick(up + Duration::from_millis(60));
    // The tick shows the tree's list again: the driver syncs the rows and
    // the drawing.
    assert!(
        effects
            .iter()
            .any(|e| matches!(e, Effect::ShowList { title, .. } if title == TITLE)),
        "{effects:?}"
    );
    sync(&app, &mut h);
    let rows = h.access_node(h.get_widget(LIST).id()).unwrap();
    let first = rows.children().next().unwrap();
    assert_eq!(first.label().as_deref(), Some("T. dah."));
    let snap = h.get_widget(CODE_TREE).inner().snapshot().clone();
    let place = snap.place.unwrap();
    assert_eq!(snap.nodes[place].code, Code::parse("-").unwrap());
    let item = drawing(&h).children().nth(place).unwrap();
    assert_eq!(
        item.is_selected(),
        Some(true),
        "T is the place in the drawing"
    );
    let _ = app.dispatch(Command::Action(ActionId::CwKeying));
}

#[test]
fn the_dialogs_focus_order_is_rows_drawing_buttons_close() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app(dir.path());
    let mut h = opened(&mut app, (1100, 900));
    let rows = h.get_widget(LIST).id();
    let draw = h.get_widget(CODE_TREE).id();
    let close = h.get_widget(DIALOG_CLOSE).id();
    assert_eq!(
        h.focused_widget_id(),
        Some(rows),
        "the focus starts in the rows"
    );
    h.press_tab_key(false);
    assert_eq!(h.focused_widget_id(), Some(draw));
    // The size buttons (beta 7, wave 4) come before Close.
    for tag in [
        code_tree::TREE_ZOOM_IN,
        code_tree::TREE_ZOOM_OUT,
        code_tree::TREE_VIEW,
    ] {
        h.press_tab_key(false);
        assert_eq!(h.focused_widget_id(), Some(h.get_widget(tag).id()));
    }
    h.press_tab_key(false);
    assert_eq!(h.focused_widget_id(), Some(close));
}

#[test]
fn keys_in_the_drawing_walk_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app(dir.path());
    let mut h = opened(&mut app, (1100, 900));
    let draw = h.get_widget(CODE_TREE).id();
    h.focus_on(Some(draw));
    let cases = [
        (
            Key::Named(NamedKey::ArrowUp),
            CodeTreeAction::Move(CwTreeMove::Dit),
        ),
        (
            Key::Named(NamedKey::ArrowDown),
            CodeTreeAction::Move(CwTreeMove::Dah),
        ),
        (
            Key::Character("[".into()),
            CodeTreeAction::Move(CwTreeMove::Dit),
        ),
        (
            Key::Character("]".into()),
            CodeTreeAction::Move(CwTreeMove::Dah),
        ),
        (
            Key::Named(NamedKey::ArrowLeft),
            CodeTreeAction::Move(CwTreeMove::Back),
        ),
        (
            Key::Named(NamedKey::Backspace),
            CodeTreeAction::Move(CwTreeMove::Back),
        ),
        (
            Key::Named(NamedKey::Home),
            CodeTreeAction::Move(CwTreeMove::Start),
        ),
        (
            Key::Named(NamedKey::Enter),
            CodeTreeAction::Move(CwTreeMove::Again),
        ),
        (
            Key::Character(" ".into()),
            CodeTreeAction::Move(CwTreeMove::Again),
        ),
        (
            Key::Character("q".into()),
            CodeTreeAction::Move(CwTreeMove::Find('q')),
        ),
        (Key::Named(NamedKey::Escape), CodeTreeAction::Close),
    ];
    for (key, want) in cases {
        h.process_text_event(key_event(key.clone()));
        let (got, from) = h
            .pop_action::<CodeTreeAction>()
            .unwrap_or_else(|| panic!("{key:?} gave no action"));
        assert_eq!(got, want, "{key:?}");
        assert_eq!(from, draw);
    }
    // Right does nothing: a node has two children and no first one.
    h.process_text_event(key_event(Key::Named(NamedKey::ArrowRight)));
    assert!(h.pop_action::<CodeTreeAction>().is_none());
    // The rows hand the walking keys to the app as list keys.
    let rows = h.get_widget(LIST).id();
    h.focus_on(Some(rows));
    for (key, want) in [
        (Key::Character("[".into()), ListKey::Char('[')),
        (Key::Character("]".into()), ListKey::Char(']')),
        (Key::Named(NamedKey::ArrowLeft), ListKey::Left),
        (Key::Named(NamedKey::Backspace), ListKey::Backspace),
        (Key::Named(NamedKey::Home), ListKey::Home),
    ] {
        h.process_text_event(key_event(key.clone()));
        let (got, _) = h
            .pop_action::<textweaver_xilem::dialog::DialogAction>()
            .unwrap_or_else(|| panic!("{key:?} gave no action"));
        assert_eq!(
            got,
            textweaver_xilem::dialog::DialogAction::Key(want),
            "{key:?}"
        );
    }
}

#[test]
fn a_click_and_a_screen_readers_click_both_move() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app(dir.path());
    let mut h = opened(&mut app, (1100, 900));
    let draw = h.get_widget(CODE_TREE).id();
    // A screen reader's Click on the item of K.
    let k_code = Code::parse("-.-").unwrap();
    let k = textweaver_app::CodeTree::new().index(k_code).unwrap();
    let node = drawing(&h).children().nth(k).unwrap().locate().0;
    h.process_access_event(ActionRequest {
        action: Action::Click,
        target_tree: TreeId::ROOT,
        target_node: node,
        data: None,
    });
    let (got, _) = h
        .pop_action::<CodeTreeAction>()
        .expect("routed to the drawing");
    assert_eq!(got, CodeTreeAction::Move(CwTreeMove::To(k_code)));
    // A pointer click on the circle of a node drawn in view, not the place.
    let model = textweaver_app::CodeTree::new();
    let room = h.get_widget(CODE_TREE).ctx().border_box().size().height;
    let (target, bounds) = {
        let tree = drawing(&h);
        let top = tree.bounding_box().expect("bounds").y0;
        tree.children()
            .enumerate()
            .skip(1)
            .filter_map(|(i, n)| n.bounding_box().map(|b| (i, b)))
            .find(|(_, b)| b.y0 >= top && b.y1 <= top + room)
            .map(|(i, b)| (model.nodes()[i].code, b))
            .expect("a node drawn in view")
    };
    h.mouse_move(masonry::kurbo::Point::new(
        (bounds.x0 + bounds.x1) / 2.0,
        (bounds.y0 + bounds.y1) / 2.0,
    ));
    h.mouse_button_press(None);
    h.mouse_button_release(None);
    let (got, from) = h.pop_action::<CodeTreeAction>().expect("a click moves");
    assert_eq!(got, CodeTreeAction::Move(CwTreeMove::To(target)));
    assert_eq!(from, draw);
    // The app makes the move the click asked for.
    let _ = app.cw_tree_do(CwTreeMove::To(target));
    assert_eq!(app.cw_tree_view().unwrap().at, target);
}

#[test]
fn dit_edges_are_dotted_and_dah_edges_solid_in_the_text_ink() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app(dir.path());
    let h = opened(&mut app, (1100, 900));
    let plan = h.get_widget(CODE_TREE).inner().plan();
    let mut dits = 0;
    let mut dahs = 0;
    let mut widths = (None, None);
    for d in &plan {
        if let Drawn::Edge {
            dah,
            dotted,
            width,
            ink,
            ..
        } = *d
        {
            assert_eq!(ink, Ink::Text, "every line is in the text ink");
            assert_eq!(dotted, !dah, "dit lines dotted, dah lines solid");
            if dah {
                dahs += 1;
                widths.1 = Some(width);
            } else {
                dits += 1;
                widths.0 = Some(width);
            }
        }
    }
    assert!(dits > 0 && dahs > 0);
    let (dit_w, dah_w) = (widths.0.unwrap(), widths.1.unwrap());
    assert!(
        (dah_w - dit_w * 1.5).abs() < 1e-9,
        "a dah line is half again as wide"
    );
}

#[test]
fn the_place_and_the_last_keyed_node_are_marked_by_shape() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app(dir.path());
    let mut h = opened(&mut app, (1100, 900));
    let _ = app.cw_tree_do(CwTreeMove::Find('k'));
    sync(&app, &mut h);
    let w = h.get_widget(CODE_TREE);
    let snap = w.inner().snapshot().clone();
    let plan = w.inner().plan();
    let place = snap.place.unwrap();
    for d in &plan {
        if let Drawn::Node {
            node,
            shape,
            fill,
            glyph,
            rings,
            outline,
        } = *d
        {
            assert_eq!(outline, Ink::Text);
            if node == 0 {
                assert_eq!(shape, Shape::Square, "the start is a square");
            }
            if node == place {
                assert_eq!(fill, Ink::Text, "the place is filled");
                assert_eq!(glyph, Some(Ink::Background));
                assert_eq!(rings, 1);
            } else {
                assert_eq!(fill, Ink::Background);
                assert_eq!(rings, 0);
            }
            if snap.nodes[node].mark.is_empty() && node != 0 {
                assert_eq!(shape, Shape::SmallCircle);
            }
        }
    }
}

#[test]
fn the_smallest_cell_is_kept_and_the_place_stays_in_view() {
    // Small windows: the drawing has far less room than its 27 leaves
    // need, so the whole tree stays at the floor of 24 and scrolls with
    // the place. Where the drawing has a cell of room the place shows
    // whole; with less, the place is centered in it.
    for height in [600, 480] {
        let dir = tempfile::tempdir().unwrap();
        let mut app = app(dir.path());
        // The narrowest window textweaver allows: ten columns do not fit.
        let mut h = opened(&mut app, (420, height));
        for at in ["...---...", "-----", "."] {
            let _ = app.cw_tree_do(CwTreeMove::To(Code::parse(at).unwrap()));
            sync(&app, &mut h);
            let w = h.get_widget(CODE_TREE);
            let room = w.ctx().border_box().size().height;
            let place = w.inner().snapshot().place.unwrap();
            let tree = drawing(&h);
            let b = tree
                .children()
                .nth(place)
                .unwrap()
                .bounding_box()
                .expect("bounds");
            let frame = tree.bounding_box().expect("bounds");
            let top = frame.y0;
            let bottom = top + room;
            let (left, right) = (frame.x0, frame.x0 + w.ctx().border_box().size().width);
            // The smallest cell is kept: a node is never under 24 pixels.
            assert!(b.width() >= 24.0, "{height}, {at}: {b:?}");
            // The place's column is in view: the drawing scrolls sideways
            // to the deep columns too.
            assert!(
                b.x0 >= left - 1.0 && b.x1 <= right + 1.0,
                "{height}, {at}: the place {b:?} is in view, {left} to {right}"
            );
            assert!(!code_tree::fit_of(&mut h).fits, "{height}: it scrolls");
            let cell = h.get_widget(CODE_TREE).inner().cell();
            assert_eq!(cell, code_tree::FLOOR_CELL, "{height}");
            let w = h.get_widget(CODE_TREE);
            let room = w.ctx().border_box().size().height;
            let tree = drawing(&h);
            let b = tree
                .children()
                .nth(place)
                .unwrap()
                .bounding_box()
                .expect("bounds");
            // At 600 pixels the drawing has a cell of room at least, and
            // the place is wholly in view there.
            if height == 600 {
                assert!(
                    room >= cell,
                    "600: the drawing has {room} pixels, under a cell of {cell}"
                );
            }
            if room >= cell {
                assert!(
                    b.y0 >= top - 1.0 && b.y1 <= bottom + 1.0,
                    "{height}, {at}: the place {b:?} is in view, {top} to {bottom}"
                );
            } else {
                let mid = (b.y0 + b.y1) / 2.0;
                assert!(
                    (mid - (top + bottom) / 2.0).abs() < 1.0,
                    "{height}, {at}: the place {b:?} is centered in {top} to {bottom}"
                );
            }
        }
        // Close is still in the window.
        let close = h
            .access_node(h.get_widget(DIALOG_CLOSE).id())
            .unwrap()
            .bounding_box()
            .expect("bounds");
        assert!(
            close.y1 <= f64::from(height) + 1e-9,
            "Close {close:?} is in the window"
        );
    }
}

// ---- The dialog's size and shape (beta 7, wave 4, lane T) ----

/// The open dialog's accessibility tree, one line per node with the
/// printer `tree_snapshots.rs` uses, and each node's keyboard shortcut.
/// The drawing is one line with its count of items: its items are in
/// `every_node_is_a_tree_item_with_name_level_and_expanded_state`.
fn whole_dialog(h: &TestHarness<Root>) -> String {
    fn walk(
        n: accesskit_consumer::NodeRef<'_>,
        focus: Option<accesskit_consumer::FullNodeId>,
        depth: usize,
        out: &mut String,
    ) {
        if n.role() == Role::TextRun {
            return;
        }
        let mut line = crate::tree_snapshots::describe(&n, focus);
        if let Some(k) = n.data().keyboard_shortcut() {
            let _ = write!(line, " key {k:?}");
        }
        if n.role() == Role::Tree {
            let _ = write!(line, " with {} items", n.children().count());
            let _ = writeln!(out, "{}- {line}", "  ".repeat(depth));
            return;
        }
        let _ = writeln!(out, "{}- {line}", "  ".repeat(depth));
        for c in n.children() {
            walk(c, focus, depth + 1, out);
        }
    }
    let focus = h
        .focused_widget_id()
        .and_then(|w| h.access_node(w))
        .map(|n| n.id());
    let mut stack = vec![h.access_tree().state().root()];
    while let Some(n) = stack.pop() {
        if n.role() == Role::Dialog || n.role() == Role::AlertDialog {
            let mut out = String::new();
            walk(n, focus, 0, &mut out);
            return out;
        }
        stack.extend(n.children().rev());
    }
    panic!("no dialog is open");
}

/// The tab order from the rows: every control the focus reaches, by id.
fn tab_order(h: &mut TestHarness<Root>) -> Vec<masonry::core::WidgetId> {
    let rows = h.get_widget(LIST).id();
    h.focus_on(Some(rows));
    let mut seen = vec![rows];
    for _ in 0..8 {
        h.press_tab_key(false);
        match h.focused_widget_id() {
            Some(id) if id == rows => break,
            Some(id) => seen.push(id),
            None => break,
        }
    }
    seen
}

#[test]
fn the_tree_fills_the_window_and_other_dialogs_do_not() {
    use masonry::kurbo::Size;
    use textweaver_xilem::dialog::{FILL_MARGIN, WIDTH_TEXT, card_size};
    for (w, ht) in [(1600, 900), (1100, 900), (700, 500)] {
        let dir = tempfile::tempdir().unwrap();
        let mut app = app(dir.path());
        let h = opened(&mut app, (w, ht));
        let card = h.get_widget(code_tree::TREE_CARD).ctx().border_box().size();
        let want = (
            f64::from(w) - FILL_MARGIN * 2.0,
            f64::from(ht) - FILL_MARGIN * 2.0,
        );
        assert!(
            (card.width - want.0).abs() < 1.0 && (card.height - want.1).abs() < 1.0,
            "{w} by {ht}: the card is {card:?}, not {want:?}"
        );
    }
    // Every other dialog keeps its width and its own height.
    let other = card_size(Size::new(1600.0, 900.0), false, WIDTH_TEXT, 300.0);
    assert_eq!(other, Size::new(WIDTH_TEXT, 300.0));
    let tall = card_size(Size::new(1600.0, 500.0), false, WIDTH_TEXT, 900.0);
    assert_eq!(tall, Size::new(WIDTH_TEXT, 500.0 - FILL_MARGIN * 2.0));
    let narrow = card_size(Size::new(400.0, 500.0), false, WIDTH_TEXT, 100.0);
    assert_eq!(narrow.width, 400.0 - FILL_MARGIN * 2.0);
}

#[test]
fn wide_the_rows_sit_beside_the_drawing_and_narrow_above_it() {
    let mut orders = Vec::new();
    let mut rows_text = Vec::new();
    let mut trees = Vec::new();
    for (w, ht, wide) in [(1400, 900, true), (800, 900, false)] {
        let dir = tempfile::tempdir().unwrap();
        let mut app = app(dir.path());
        let mut h = opened(&mut app, (w, ht));
        let rows_id = h.get_widget(LIST).id();
        h.focus_on(Some(rows_id));
        let _ = h.redraw();
        trees.push(whole_dialog(&h));
        let card = h.get_widget(code_tree::TREE_CARD);
        assert_eq!(card.inner().is_side_by_side(), wide, "{w}");
        let list = h.access_node(h.get_widget(LIST).id()).unwrap();
        let lb = list.bounding_box().expect("bounds");
        let rows: Vec<String> = list
            .children()
            .map(|r| r.label().unwrap_or_default().to_string())
            .collect();
        let db = drawing(&h).bounding_box().expect("bounds");
        let close = h
            .access_node(h.get_widget(DIALOG_CLOSE).id())
            .unwrap()
            .bounding_box()
            .expect("bounds");
        if wide {
            assert!(
                db.x0 >= lb.x1,
                "{w}: the drawing {db:?} right of the rows {lb:?}"
            );
            assert!(db.y0 <= lb.y0, "{w}: the drawing starts at the top");
            assert!(
                db.height() > lb.height(),
                "{w}: the drawing is the full height"
            );
        } else {
            assert!(
                db.y0 >= lb.y1,
                "{w}: the drawing {db:?} below the rows {lb:?}"
            );
        }
        assert!(close.y0 >= db.y1, "{w}: Close below the drawing");
        // The same order in both shapes, by tag.
        let ids = tab_order(&mut h);
        let name = |id| {
            [
                ("rows", Some(h.get_widget(LIST).id())),
                ("drawing", Some(h.get_widget(CODE_TREE).id())),
                ("zoom in", Some(h.get_widget(code_tree::TREE_ZOOM_IN).id())),
                (
                    "zoom out",
                    Some(h.get_widget(code_tree::TREE_ZOOM_OUT).id()),
                ),
                ("view", Some(h.get_widget(code_tree::TREE_VIEW).id())),
                ("close", Some(h.get_widget(DIALOG_CLOSE).id())),
            ]
            .into_iter()
            .find(|(_, i)| *i == Some(id))
            .map_or("other", |(n, _)| n)
        };
        orders.push(ids.into_iter().map(name).collect::<Vec<_>>());
        rows_text.push(rows);
    }
    assert_eq!(
        orders[0],
        ["rows", "drawing", "zoom in", "zoom out", "view", "close"]
    );
    assert_eq!(orders[0], orders[1], "one focus order in both shapes");
    assert_eq!(
        rows_text[0], rows_text[1],
        "the six rows alike in both shapes"
    );
    assert_eq!(trees[0], trees[1], "one accessibility tree in both shapes");
    let mut text = String::from(
        "The Morse code tree's dialog as a screen reader finds it, in both\n\
         shapes (rows beside the drawing, and above it), with the focus on\n\
         the rows, and the focus order from the rows. Written by\n\
         tests/it/code_tree.rs; update with TEXTWEAVER_UPDATE_SNAPSHOTS=1.\n\n",
    );
    for (shape, (tree, order)) in ["beside", "above"].iter().zip(trees.iter().zip(&orders)) {
        let _ = writeln!(text, "Rows {shape} the drawing:");
        text.push_str(tree);
        let _ = writeln!(text, "Focus order: {}", order.join(", "));
        text.push('\n');
    }
    compare("code_tree_shapes", &text);
}

#[test]
fn the_buttons_say_what_they_do_and_the_view_button_follows() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app(dir.path());
    let mut h = opened(&mut app, (1400, 900));
    let name =
        |h: &TestHarness<Root>,
         tag: masonry::core::WidgetTag<textweaver_xilem::widgets::ActionButton>| {
            h.access_node(h.get_widget(tag).id())
                .unwrap()
                .label()
                .unwrap_or_default()
                .to_string()
        };
    assert_eq!(name(&h, code_tree::TREE_ZOOM_IN), "Zoom in");
    assert_eq!(name(&h, code_tree::TREE_ZOOM_OUT), "Zoom out");
    assert_eq!(name(&h, code_tree::TREE_VIEW), "Follow my place");
    // A press is a size change the driver hands the app.
    let id = h.get_widget(code_tree::TREE_ZOOM_IN).id();
    assert_eq!(
        code_tree::button_of(&mut h, id),
        Some(textweaver_app::CwTreeSize::Larger)
    );
    let close = h.get_widget(DIALOG_CLOSE).id();
    assert_eq!(code_tree::button_of(&mut h, close), None);
    let fit = code_tree::fit_of(&mut h);
    let _ = app.cw_tree_size(textweaver_app::CwTreeSize::Switch, fit);
    sync(&app, &mut h);
    assert_eq!(name(&h, code_tree::TREE_VIEW), "Whole tree");
    assert_eq!(
        app.settings().speech.cw.tree_view,
        textweaver_app::store::CwTreeViewMode::Follow
    );
}

#[test]
fn page_keys_and_end_size_the_drawing_and_chords_go_to_the_driver() {
    use textweaver_app::CwTreeSize;
    let dir = tempfile::tempdir().unwrap();
    let mut app = app(dir.path());
    let mut h = opened(&mut app, (1400, 900));
    let draw = h.get_widget(CODE_TREE).id();
    h.focus_on(Some(draw));
    for (key, want) in [
        (NamedKey::PageUp, CwTreeSize::Larger),
        (NamedKey::PageDown, CwTreeSize::Smaller),
        (NamedKey::End, CwTreeSize::Switch),
    ] {
        h.process_text_event(key_event(Key::Named(key)));
        let (got, _) = h.pop_action::<CodeTreeAction>().expect("a size key");
        assert_eq!(got, CodeTreeAction::Size(want), "{key:?}");
    }
    // The app's larger text key, in the drawing: the chord goes to the
    // driver, whose keymap names it the text size command.
    let platform = textweaver_app::keymap::Platform::current();
    let larger = app.keymap().chords_for(ActionId::TextLarger);
    let chord = larger.first().expect("a key for larger text");
    h.process_text_event(TextEvent::Keyboard(textweaver_xilem::keys::press(
        chord, platform,
    )));
    let (got, _) = h.pop_action::<CodeTreeAction>().expect("a chord");
    assert_eq!(got, CodeTreeAction::Chord(*chord));
    assert_eq!(
        code_tree::size_of_command(
            app.keymap()
                .lookup(chord, textweaver_app::keymap::Layer::Global)
        ),
        Some(CwTreeSize::Larger)
    );
    // The rows hand Page Up, Page Down and End to the driver as list keys;
    // the driver sizes the drawing with them while the tree is drawn.
    let rows = h.get_widget(LIST).id();
    h.focus_on(Some(rows));
    for (key, want) in [
        (NamedKey::PageUp, ListKey::PageUp),
        (NamedKey::PageDown, ListKey::PageDown),
        (NamedKey::End, ListKey::End),
    ] {
        h.process_text_event(key_event(Key::Named(key)));
        let (got, _) = h
            .pop_action::<textweaver_xilem::dialog::DialogAction>()
            .expect("a list key");
        assert_eq!(got, textweaver_xilem::dialog::DialogAction::Key(want));
        assert!(code_tree::size_of_list_key(want).is_some());
    }
    // Only those keys and only the text size commands are taken.
    assert_eq!(code_tree::size_of_list_key(ListKey::Home), None);
    assert_eq!(code_tree::size_of_list_key(ListKey::Up), None);
    assert_eq!(
        code_tree::size_of_command(Some(ActionId::TextLarger)),
        Some(CwTreeSize::Larger)
    );
    assert_eq!(
        code_tree::size_of_command(Some(ActionId::TextSmaller)),
        Some(CwTreeSize::Smaller)
    );
    assert_eq!(
        code_tree::size_of_command(Some(ActionId::TextSizeReset)),
        Some(CwTreeSize::Whole)
    );
    assert_eq!(code_tree::size_of_command(Some(ActionId::Help)), None);
    assert_eq!(
        code_tree::size_of_command(Some(ActionId::ContentsPanel)),
        None
    );
    assert_eq!(code_tree::size_of_command(None), None);
}

#[test]
fn the_whole_tree_and_following_draw_at_their_sizes() {
    use textweaver_app::CwTreeSize;
    let dir = tempfile::tempdir().unwrap();
    let mut app = app(dir.path());
    let mut h = opened(&mut app, (1600, 900));
    // The whole tree: every node inside the drawing.
    let inside = |h: &TestHarness<Root>| {
        let tree = drawing(h);
        let frame = tree.bounding_box().expect("bounds");
        tree.children().filter_map(|n| n.bounding_box()).all(|b| {
            b.x0 >= frame.x0 - 1.0
                && b.x1 <= frame.x1 + 1.0
                && b.y0 >= frame.y0 - 1.0
                && b.y1 <= frame.y1 + 1.0
        })
    };
    let fit = code_tree::fit_of(&mut h);
    assert!(fit.fits, "{fit:?}");
    assert!(inside(&h), "the whole tree is in view");
    let whole = h.get_widget(CODE_TREE).inner().cell();
    assert!(whole >= code_tree::FLOOR_CELL, "{whole}");
    // Follow at 300 percent: the cell is 96 and the place is in view.
    let _ = app.update_settings(|s| s.speech.cw.tree_zoom = 275);
    let _ = app.cw_tree_size(CwTreeSize::Switch, fit);
    let _ = app.cw_tree_size(CwTreeSize::Larger, fit);
    let _ = app.cw_tree_do(CwTreeMove::To(Code::parse("...--").unwrap()));
    sync(&app, &mut h);
    let w = h.get_widget(CODE_TREE);
    assert_eq!(w.inner().cell(), code_tree::MIN_CELL * 3.0);
    let place = w.inner().snapshot().place.unwrap();
    let tree = drawing(&h);
    let frame = tree.bounding_box().expect("bounds");
    let b = tree.children().nth(place).unwrap().bounding_box().unwrap();
    assert!(
        b.x0 >= frame.x0 - 1.0
            && b.x1 <= frame.x1 + 1.0
            && b.y0 >= frame.y0 - 1.0
            && b.y1 <= frame.y1 + 1.0,
        "the place {b:?} in {frame:?}"
    );
}

/// The card's five parts' bounds in the window: title, rows, legend (or
/// `None` when hidden), drawing, footer.
fn parts(h: &TestHarness<Root>) -> Vec<Option<masonry::kurbo::Rect>> {
    let card = h.get_widget(code_tree::TREE_CARD);
    card.children()
        .iter()
        .map(|c| (!c.ctx().is_stashed()).then(|| c.ctx().bounding_box()))
        .collect()
}

#[test]
fn in_a_short_window_nothing_crosses_the_footer() {
    // Wide and short, stacked and short, and the smallest window
    // textweaver allows: the drawing gives way, then the rows scroll; no
    // part reaches into the footer.
    for (w, ht) in [(1000, 500), (1000, 400), (700, 400), (420, 320)] {
        let dir = tempfile::tempdir().unwrap();
        let mut app = app(dir.path());
        let h = opened(&mut app, (w, ht));
        let p = parts(&h);
        let footer = p[4].expect("the footer is shown");
        for (name, part) in ["title", "rows", "legend", "drawing"].iter().zip(&p) {
            if let Some(b) = part {
                assert!(
                    b.y1 <= footer.y0 + 0.5,
                    "{w} by {ht}: the {name} {b:?} crosses the footer {footer:?}"
                );
            }
        }
        // The rows keep one row at least.
        let rows = p[1].expect("the rows are shown");
        assert!(
            rows.height() >= textweaver_xilem::dialog::LIST_ROW_H - 0.5,
            "{w} by {ht}: rows {rows:?}"
        );
        let wide = h.get_widget(code_tree::TREE_CARD).inner().is_side_by_side();
        let hidden = h.get_widget(code_tree::TREE_CARD).inner().legend_hidden();
        eprintln!("{w} by {ht}: wide {wide}, legend hidden {hidden}, parts {p:?}");
    }
    // A short window that is tall enough keeps the legend, and the
    // stacked drawing has one smallest cell of height at least.
    let dir = tempfile::tempdir().unwrap();
    let mut app = app(dir.path());
    let h = opened(&mut app, (700, 500));
    let p = parts(&h);
    assert!(p[2].is_some(), "the legend is shown at 700 by 500");
    let drawing_h = p[3].expect("the drawing").height();
    assert!(
        drawing_h >= code_tree::FLOOR_CELL - 0.5,
        "700 by 500: the drawing is {drawing_h} high"
    );
}

#[test]
fn the_column_gives_way_in_order() {
    use code_tree::{ColumnFit, column_fit};
    // Room for everything: the rows at their full height.
    let f = column_fit(600.0, 40.0, 216.0, 36.0, 50.0, 8.0, Some(24.0));
    assert_eq!(
        f,
        ColumnFit {
            list: 216.0,
            legend: true,
            drawing: 600.0 - 40.0 - 216.0 - 8.0 - 50.0
        }
    );
    // Short: the drawing keeps one smallest cell, the rows give way.
    let f = column_fit(250.0, 40.0, 216.0, 36.0, 50.0, 8.0, Some(24.0));
    assert!(f.legend);
    assert_eq!(f.drawing, 24.0);
    assert_eq!(f.list, 250.0 - 40.0 - 8.0 - 50.0 - 24.0);
    // Shorter: one row is left, and then the legend goes.
    let f = column_fit(140.0, 40.0, 216.0, 36.0, 50.0, 8.0, Some(24.0));
    assert!(!f.legend);
    assert_eq!(f.list, 140.0 - 40.0 - 24.0);
    assert_eq!(f.drawing, 24.0);
    // Beside the drawing: no drawing in the column.
    let f = column_fit(300.0, 40.0, 216.0, 36.0, 50.0, 8.0, None);
    assert_eq!(f.drawing, 0.0);
    assert!(f.legend);
    assert_eq!(f.list, 300.0 - 40.0 - 8.0 - 50.0);
}

#[test]
fn the_keys_the_buttons_show_work_while_they_have_the_focus() {
    use textweaver_app::CwTreeSize;
    let dir = tempfile::tempdir().unwrap();
    let mut app = app(dir.path());
    let mut h = opened(&mut app, (1400, 900));
    for tag in [
        code_tree::TREE_ZOOM_IN,
        code_tree::TREE_ZOOM_OUT,
        code_tree::TREE_VIEW,
    ] {
        let id = h.get_widget(tag).id();
        h.focus_on(Some(id));
        for (key, want) in [
            (NamedKey::PageUp, CwTreeSize::Larger),
            (NamedKey::PageDown, CwTreeSize::Smaller),
            (NamedKey::End, CwTreeSize::Switch),
        ] {
            h.process_text_event(key_event(Key::Named(key)));
            let (got, _) = h
                .pop_action::<CodeTreeAction>()
                .expect("the card takes the key");
            assert_eq!(got, CodeTreeAction::Size(want), "{key:?}");
        }
        // The app's larger text key goes to the driver from here too.
        let platform = textweaver_app::keymap::Platform::current();
        let larger = app.keymap().chords_for(ActionId::TextLarger);
        let chord = larger.first().expect("a key for larger text");
        h.process_text_event(TextEvent::Keyboard(textweaver_xilem::keys::press(
            chord, platform,
        )));
        let (got, _) = h.pop_action::<CodeTreeAction>().expect("a chord");
        assert_eq!(got, CodeTreeAction::Chord(*chord));
    }
    // Close takes them as well; Tab still moves on.
    let close = h.get_widget(DIALOG_CLOSE).id();
    h.focus_on(Some(close));
    h.process_text_event(key_event(Key::Named(NamedKey::PageUp)));
    let (got, _) = h.pop_action::<CodeTreeAction>().expect("from Close");
    assert_eq!(got, CodeTreeAction::Size(CwTreeSize::Larger));
}

#[test]
fn a_whole_tree_that_scrolls_is_said_once_per_change() {
    use masonry::core::WindowEvent;
    use masonry::dpi::PhysicalSize;
    let dir = tempfile::tempdir().unwrap();
    let mut app = app(dir.path());
    // Too small for the whole tree: said once on opening.
    let mut h = opened(&mut app, (420, 480));
    assert!(!code_tree::fit_of(&mut h).fits);
    assert!(code_tree::scroll_news(&mut h), "said on opening");
    let _ = h.redraw();
    assert!(!code_tree::scroll_news(&mut h), "not again on a frame");
    // Large enough: nothing; small again: said again, once.
    let _ = h.process_window_event(WindowEvent::Resize(PhysicalSize::new(1600, 1000)));
    let _ = h.redraw();
    assert!(code_tree::fit_of(&mut h).fits);
    assert!(!code_tree::scroll_news(&mut h));
    let _ = h.process_window_event(WindowEvent::Resize(PhysicalSize::new(420, 480)));
    let _ = h.redraw();
    assert!(code_tree::scroll_news(&mut h), "said after the resize");
    assert!(!code_tree::scroll_news(&mut h));
    // What the driver then says.
    let said = app.cw_tree_whole_scrolls();
    assert!(!said.is_empty());
    assert_eq!(app.status_text(), "Whole tree, smallest size. It scrolls.");
}

#[test]
fn following_the_place_says_nothing_of_scrolling() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app(dir.path());
    let _ = app.update_settings(|s| {
        s.speech.cw.tree_view = textweaver_app::store::CwTreeViewMode::Follow;
    });
    let mut h = opened(&mut app, (420, 480));
    assert!(!code_tree::scroll_news(&mut h));
    assert!(app.cw_tree_whole_scrolls().is_empty());
}

/// The drawing's real cell and direction for the extended set, with the
/// rows and the legend shown, and what the whole card's room would give.
#[test]
fn the_drawings_real_cells_at_two_screen_sizes() {
    use code_tree::{Direction, fitting_cell};
    use masonry::kurbo::Size;
    for (w, ht) in [(1366, 768), (1920, 1080)] {
        let dir = tempfile::tempdir().unwrap();
        let mut app = app(dir.path());
        let mut h = opened(&mut app, (w, ht));
        assert!(h.get_widget(code_tree::TREE_CARD).inner().is_side_by_side());
        let tree = h.get_widget(CODE_TREE);
        let room = tree.ctx().border_box().size();
        let extent = tree.inner().snapshot().extent();
        let cell = tree.inner().cell();
        let chosen = tree.inner().direction();
        let across = fitting_cell(room, extent, Direction::Across);
        let down = fitting_cell(room, extent, Direction::Down);
        // Without the column of rows and legend: the drawing as wide as
        // the card, as high as now.
        let p = parts(&h);
        let left = p[0].expect("title").x0;
        let full = Size::new(p[3].expect("drawing").x1 - left, room.height);
        let full_across = fitting_cell(full, extent, Direction::Across);
        let full_down = fitting_cell(full, extent, Direction::Down);
        eprintln!(
            "{w} by {ht}: {} leaves, {} levels; drawing {room:?}; cell {cell:.2} {chosen:?}; \
             across {across:?}, down {down:?}; without the column {full:?}: \
             across {full_across:?}, down {full_down:?}",
            extent.leaves, extent.levels
        );
        assert!(code_tree::fit_of(&mut h).fits, "{w} by {ht}: fits");
        assert!(cell >= code_tree::FLOOR_CELL, "{w} by {ht}: {cell}");
    }
}

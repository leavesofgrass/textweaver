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
    let _ = app.update_settings(|s| s.speech.cw.keyer = CwKeyer::Straight);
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
fn the_dialogs_focus_order_is_rows_drawing_close() {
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
    // Small windows: the drawing has far less room than its 42 rows need.
    // At 600 pixels it has more than two cells and shows the place whole;
    // at 480 it has less than one, and the place is centered in it.
    for (height, whole) in [(600, true), (480, false)] {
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
            // The known limit: at 480 pixels the drawing has under one
            // cell of height, so only the place's own node shows.
            assert_eq!(room < 24.0, !whole, "{height}: {room} pixels");
            if whole {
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

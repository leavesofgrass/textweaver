//! Phase 2 authoring and navigation (Agent P2b), driven through
//! `App::dispatch` without a terminal: structure while editing, the
//! outline, editing basics, citations, export and preview, spell checking,
//! tables, links and footnotes, run-time settings, notes, find and replace,
//! and templates.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use textweaver_app::a11y::{Announcer, Priority};
use textweaver_app::core::{CharPos, CharRange};
use textweaver_app::keymap::ActionId;
use textweaver_app::store::Paths;
use textweaver_app::{
    App, AppConfig, Command, Confirm, Effect, Mode, PromptKey, PromptPurpose, ReplaceStep,
    SearchOptions,
};

#[derive(Clone, Default)]
struct Said(Arc<Mutex<Vec<String>>>);

impl Said {
    fn all(&self) -> Vec<String> {
        self.0.lock().unwrap().clone()
    }
    fn any(&self, needle: &str) -> bool {
        self.all().iter().any(|s| s.contains(needle))
    }
    fn clear(&self) {
        self.0.lock().unwrap().clear();
    }
}

impl Announcer for Said {
    fn announce(&mut self, text: &str, _priority: Priority) {
        self.0.lock().unwrap().push(text.to_owned());
    }
}

/// A silent app with persistence under a temporary folder, a file written
/// there, and a launcher that records what it was asked to open.
struct Rig {
    app: App,
    said: Said,
    opened: Arc<Mutex<Vec<String>>>,
    dir: PathBuf,
    paths: Paths,
    _tmp: tempfile::TempDir,
}

impl Rig {
    fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().to_owned();
        let paths = Paths::under(&dir.join("home"));
        let said = Said::default();
        let mut app = App::new(AppConfig {
            paths: Some(paths.clone()),
            announcer: Box::new(said.clone()),
            ..AppConfig::for_tests()
        });
        let opened = Arc::new(Mutex::new(Vec::new()));
        let sink = opened.clone();
        app.set_launcher(Arc::new(move |target: &str| {
            sink.lock().unwrap().push(target.to_owned());
            Ok(())
        }));
        Rig {
            app,
            said,
            opened,
            dir,
            paths,
            _tmp: tmp,
        }
    }

    /// Writes `name` with `text` and opens it.
    fn open(&mut self, name: &str, text: &str) -> PathBuf {
        let path = self.dir.join(name);
        std::fs::write(&path, text).unwrap();
        self.app.open(&path).unwrap();
        path
    }

    /// Dispatches, then waits for the background writer (saves, bookmarks)
    /// and applies its results, as the event loop's next tick would.
    fn send(&mut self, cmd: Command) -> Vec<Effect> {
        let effects = self.app.dispatch(cmd);
        self.app.wait_for_writes();
        effects
    }

    fn act(&mut self, a: ActionId) -> Vec<Effect> {
        self.send(Command::Action(a))
    }

    fn status(&self) -> String {
        self.app.status_text().to_owned()
    }

    fn cursor(&self) -> CharPos {
        self.app.session().unwrap().cursor
    }

    /// The text from the cursor, `n` chars.
    fn at_cursor(&self, n: usize) -> String {
        let s = self.app.session().unwrap();
        s.doc
            .slice(CharRange::new(s.cursor, s.cursor.saturating_add(n)))
    }

    fn text(&self) -> String {
        self.app.session().unwrap().doc.text().to_string()
    }

    fn type_text(&mut self, text: &str) {
        for c in text.chars() {
            self.send(Command::Insert(c.to_string()));
        }
    }

    /// A tick after typing has paused.
    fn pause(&mut self) {
        self.app.tick(Instant::now() + Duration::from_millis(400));
    }
}

const ESSAY: &str = "# Essay\n\nIntro paragraph with **bold** words.\n\n## Methods\n\nWe measured [things](https://example.org) carefully.\n\n- first item\n- second item\n\n## Results\n\n| Name | Age |\n|---|---|\n| Ada | 36 |\n| Bob | 41 |\n";

// Structure while editing.

#[test]
fn heading_navigation_works_in_edit_mode_on_the_source() {
    let mut r = Rig::new();
    r.open("essay.md", ESSAY);
    r.act(ActionId::ToggleEditMode);
    assert_eq!(r.app.mode(), Mode::Edit);
    // Alt+H in the terminal: the next heading, at its text.
    r.act(ActionId::SkipNextHeading);
    assert_eq!(r.at_cursor(7), "Methods");
    assert!(r.status().contains("Methods"), "{}", r.status());
    r.act(ActionId::SkipNextHeading);
    assert_eq!(r.at_cursor(7), "Results");
    r.act(ActionId::SkipPreviousHeading);
    assert_eq!(r.at_cursor(7), "Methods");
    // The editor's caret followed.
    let head = r
        .app
        .edit_session()
        .unwrap()
        .editor()
        .unwrap()
        .selection()
        .head;
    assert_eq!(head, r.cursor());
    // Lists, links, and tables too.
    r.act(ActionId::NextLink);
    assert_eq!(r.at_cursor(6), "things");
    r.act(ActionId::NextListItem);
    assert_eq!(r.at_cursor(10), "first item");
    r.act(ActionId::NextTable);
    assert!(r.at_cursor(6).starts_with("| Name"), "{:?}", r.at_cursor(6));
    // Say position names the heading above, without its # marks.
    r.act(ActionId::SayPosition);
    assert!(
        r.status().contains("Under heading Results."),
        "{}",
        r.status()
    );
}

#[test]
fn typing_a_heading_is_found_after_a_pause() {
    let mut r = Rig::new();
    r.open("essay.md", ESSAY);
    r.act(ActionId::ToggleEditMode);
    r.act(ActionId::DocumentEnd);
    r.send(Command::MoveCaret {
        by: textweaver_app::CaretMove::DocumentEdge,
        direction: textweaver_app::core::Direction::Forward,
        extend: false,
    });
    r.type_text("\n## Discussion\n\nMore words.\n");
    r.pause();
    // From the top: Essay, Methods, Results, Discussion.
    r.act(ActionId::DocumentStart);
    for _ in 0..4 {
        r.act(ActionId::SkipNextHeading);
    }
    assert_eq!(r.at_cursor(10), "Discussion");
    // The outline has it too, as a level-2 heading.
    let effects = r.act(ActionId::Outline);
    let items = list_items(&effects);
    assert_eq!(
        items,
        [
            "Essay, level 1",
            "Methods, level 2",
            "Results, level 2",
            "Discussion, level 2"
        ]
    );
}

#[test]
fn positions_carry_into_the_source_and_back() {
    let mut r = Rig::new();
    r.open("essay.md", ESSAY);
    // Reading: the cursor on "carefully".
    let reading = r.text();
    let at = reading.find("carefully").unwrap();
    r.send(Command::GoTo(textweaver_app::text::GoTo::Char(CharPos(at))));
    assert_eq!(r.at_cursor(9), "carefully");
    r.act(ActionId::ToggleEditMode);
    assert_eq!(r.at_cursor(9), "carefully");
    // A bookmark in the table survives the round trip.
    r.act(ActionId::ToggleEditMode);
    assert_eq!(r.app.mode(), Mode::Browse);
    assert_eq!(r.at_cursor(9), "carefully");
    let t = r.text();
    let bob = t.find("Bob").unwrap();
    r.send(Command::GoTo(textweaver_app::text::GoTo::Char(CharPos(
        bob,
    ))));
    r.act(ActionId::AddBookmark);
    r.act(ActionId::ToggleEditMode);
    let b = r.app.bookmark_position(0).unwrap();
    let s = r.app.session().unwrap();
    assert_eq!(s.doc.slice(CharRange::new(b, b.saturating_add(3))), "Bob");
    // Edit above it, save, and leave: the bookmark stays on Bob.
    let intro = r.text().find("Intro").unwrap();
    r.send(Command::GoTo(textweaver_app::text::GoTo::Char(CharPos(
        intro,
    ))));
    r.type_text("Preface. ");
    r.act(ActionId::Save);
    r.act(ActionId::ToggleEditMode);
    assert_eq!(r.app.mode(), Mode::Browse);
    let b = r.app.bookmark_position(0).unwrap();
    let s = r.app.session().unwrap();
    assert_eq!(s.doc.slice(CharRange::new(b, b.saturating_add(3))), "Bob");
    assert!(
        s.doc
            .text()
            .to_string()
            .contains("Preface. Intro paragraph"),
        "{}",
        s.doc.text()
    );
}

/// The items of the list an effect shows.
fn list_items(effects: &[Effect]) -> Vec<String> {
    effects
        .iter()
        .find_map(|e| match e {
            Effect::ShowList { items, .. } => Some(items.clone()),
            _ => None,
        })
        .unwrap_or_default()
}

/// The title of the list an effect shows.
fn list_title(effects: &[Effect]) -> String {
    effects
        .iter()
        .find_map(|e| match e {
            Effect::ShowList { title, .. } => Some(title.clone()),
            _ => None,
        })
        .unwrap_or_default()
}

impl Rig {
    /// Moves the cursor to the first `needle` in the document.
    fn go(&mut self, needle: &str) {
        let t = self.text();
        let at = t
            .find(needle)
            .unwrap_or_else(|| panic!("{needle:?} in {t:?}"));
        let pos = CharPos(t[..at].chars().count());
        self.send(Command::GoTo(textweaver_app::text::GoTo::Char(pos)));
    }

    fn opened(&self) -> Vec<String> {
        self.opened.lock().unwrap().clone()
    }

    fn wait(&mut self) {
        assert!(self.app.wait_for_background(Duration::from_secs(60)));
    }

    fn fixtures() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/p")
    }

    /// Imports the citation fixtures into the user library.
    fn with_library(&mut self) {
        let bib = Self::fixtures().join("sample.bib");
        self.act(ActionId::ImportReferences);
        self.send(Command::Answer(bib.display().to_string()));
        assert!(self.said.any("Imported"), "{:?}", self.said.all());
    }
}

// The outline.

#[test]
fn the_outline_filters_as_you_type_and_jumps() {
    let mut r = Rig::new();
    r.open("essay.md", ESSAY);
    r.go("carefully");
    let effects = r.act(ActionId::Outline);
    assert_eq!(list_title(&effects), "Outline, 3 headings");
    assert!(r.said.any("You are under Methods."), "{:?}", r.said.all());
    assert_eq!(r.app.list_filter(), Some(""));
    let effects = r.send(Command::FilterList("res".into()));
    assert_eq!(list_items(&effects), ["Results, level 2"]);
    assert_eq!(list_title(&effects), "Outline, 1 of 3 match res");
    assert_eq!(r.app.list_filter(), Some("res"));
    let effects = r.send(Command::FilterList("zzz".into()));
    assert!(list_items(&effects).is_empty());
    assert!(
        r.status().contains("No headings match zzz"),
        "{}",
        r.status()
    );
    r.send(Command::FilterList("res".into()));
    r.send(Command::Choose(0));
    assert_eq!(r.at_cursor(7), "Results");
    assert!(r.status().contains("Results"), "{}", r.status());
    assert_eq!(r.app.list_filter(), None);
    // A jump: Back returns.
    r.act(ActionId::HistoryBack);
    assert_eq!(r.at_cursor(9), "carefully");
    // Escape closes it.
    r.act(ActionId::Outline);
    r.send(Command::Cancel);
    assert_eq!(r.app.list_filter(), None);
}

#[test]
fn a_document_without_headings_says_so() {
    let mut r = Rig::new();
    r.open("plain.txt", "Just words.\n");
    let effects = r.act(ActionId::Outline);
    assert!(list_items(&effects).is_empty());
    assert_eq!(r.status(), "This document has no headings.");
}

// Editing basics.

#[test]
fn select_all_delete_words_copy_and_paste() {
    let mut r = Rig::new();
    r.open("words.md", "one two three\n");
    r.act(ActionId::ToggleEditMode);
    r.act(ActionId::SelectAll);
    let sel = r.app.edit_session().unwrap().editor().unwrap().selection();
    assert_eq!(sel.range(), CharRange::new(0, 14));
    assert_eq!(r.status(), "Selected all, 3 words.");
    // Word before the caret, from the end of "three" (Left collapses the
    // selection to its start, End goes to the end of the line).
    for (by, direction) in [
        (
            textweaver_app::CaretMove::Char,
            textweaver_app::core::Direction::Backward,
        ),
        (
            textweaver_app::CaretMove::LineEdge,
            textweaver_app::core::Direction::Forward,
        ),
    ] {
        r.send(Command::MoveCaret {
            by,
            direction,
            extend: false,
        });
    }
    r.act(ActionId::DeleteWordBefore);
    assert_eq!(r.text(), "one two \n");
    assert_eq!(r.status(), "three deleted.");
    // Word after the caret, from the start: "one " goes.
    r.act(ActionId::DocumentStart);
    r.act(ActionId::DeleteWordAfter);
    assert_eq!(r.text(), "two \n");
    // Each is one undo step.
    r.act(ActionId::Undo);
    assert_eq!(r.text(), "one two \n");
    // Copy a word, paste it at the end.
    r.send(Command::Select(CharRange::new(4, 7)));
    r.act(ActionId::Copy);
    assert_eq!(r.app.take_clipboard().as_deref(), Some("two"));
    r.send(Command::MoveCaret {
        by: textweaver_app::CaretMove::LineEdge,
        direction: textweaver_app::core::Direction::Forward,
        extend: false,
    });
    r.act(ActionId::Paste);
    assert_eq!(r.text(), "one two two\n");
    // Outside edit mode Paste says how to start editing.
    r.act(ActionId::Save);
    r.act(ActionId::ToggleEditMode);
    r.act(ActionId::Paste);
    assert!(
        r.status().starts_with("Turn on edit mode"),
        "{}",
        r.status()
    );
}

// Citations.

#[test]
fn citations_are_picked_inserted_checked_and_listed() {
    let mut r = Rig::new();
    r.open("paper.md", "# Paper\n\nAs shown.\n\n## References\n\n");
    r.with_library();
    r.act(ActionId::ToggleEditMode);
    r.go(".\n\n##");
    let effects = r.act(ActionId::InsertCitation);
    assert!(
        list_title(&effects).starts_with("Insert citation, "),
        "{effects:?}"
    );
    assert!(r.app.list_filter().is_some());
    let effects = r.send(Command::FilterList("thermometry".into()));
    let items = list_items(&effects);
    assert_eq!(items.len(), 1, "{items:?}");
    assert!(items[0].contains("Key kucsko2013"), "{items:?}");
    let effects = r.send(Command::Choose(0));
    assert!(matches!(
        effects.first(),
        Some(Effect::Prompt {
            purpose: textweaver_app::PromptPurpose::CitationLocator,
            ..
        })
    ));
    // A locator it cannot read asks again.
    let effects = r.send(Command::Answer("the intro".into()));
    assert!(r.said.any("Could not read the locator the intro"));
    assert!(matches!(effects.first(), Some(Effect::Prompt { .. })));
    r.send(Command::Answer("54".into()));
    assert!(
        r.text().contains("As shown [@kucsko2013, p. 54]."),
        "{}",
        r.text()
    );
    assert!(
        r.status().starts_with("Inserted citation of Kucsko"),
        "{}",
        r.status()
    );
    assert!(r.status().ends_with("page 54."), "{}", r.status());
    // Inside that citation a second key joins it.
    r.go("kucsko2013");
    r.act(ActionId::InsertCitation);
    r.send(Command::FilterList("fox".into()));
    r.send(Command::Choose(0));
    r.send(Command::Answer(String::new()));
    assert!(
        r.text().contains("[@kucsko2013, p. 54; @dahl1988]"),
        "{}",
        r.text()
    );
    // Check citations.
    r.act(ActionId::CheckCitations);
    assert_eq!(r.status(), "1 citation found. Every key is in the library.");
    // The bibliography, at the caret under References.
    r.act(ActionId::DocumentEnd);
    r.send(Command::MoveCaret {
        by: textweaver_app::CaretMove::DocumentEdge,
        direction: textweaver_app::core::Direction::Forward,
        extend: false,
    });
    r.act(ActionId::InsertBibliography);
    assert!(
        r.status()
            .starts_with("Inserted the bibliography, 2 entries, apa style."),
        "{}",
        r.status()
    );
    let text = r.text();
    assert!(text.contains("Dahl, R. (1988)"), "{text}");
    assert!(text.contains("Kucsko, G."), "{text}");
    // Reading: a word move onto the citation says it in words.
    r.act(ActionId::Save);
    r.act(ActionId::ToggleEditMode);
    r.go("As shown");
    r.act(ActionId::CaretNextWord);
    r.act(ActionId::CaretNextWord);
    assert!(r.status().starts_with("Citation: Kucsko"), "{}", r.status());
    assert!(r.status().contains("page 54"), "{}", r.status());
    assert!(r.status().contains("Dahl, 1988"), "{}", r.status());
}

#[test]
fn a_reference_is_added_by_doi_off_the_ui_thread() {
    let mut r = Rig::new();
    r.open("paper.md", "# Paper\n");
    let body =
        std::fs::read_to_string(Rig::fixtures().join("recorded/doi-nature12373.json")).unwrap();
    r.app.set_citation_client(Arc::new(move || {
        Box::new(textweaver_app::cite::RecordedClient::new().with(
            "https://doi.org/10.1038/nature12373",
            200,
            &body,
        ))
    }));
    let effects = r.act(ActionId::AddReference);
    assert!(matches!(
        effects.first(),
        Some(Effect::Prompt {
            purpose: textweaver_app::PromptPurpose::ReferenceIdentifier,
            ..
        })
    ));
    r.send(Command::Answer(
        "https://doi.org/10.1038/nature12373".into(),
    ));
    assert!(r.status().starts_with("Looking up"), "{}", r.status());
    r.wait();
    assert!(r.status().starts_with("Added reference "), "{}", r.status());
    let lib = std::fs::read_to_string(r.paths.data_dir.join("references.json")).unwrap();
    assert!(lib.contains("Nanometre-scale thermometry"), "{lib}");
    // A malformed identifier is refused at once.
    r.act(ActionId::AddReference);
    r.send(Command::Answer("not an id".into()));
    assert!(r.app.wait_for_background(Duration::from_secs(1)));
}

/// A reference library that cannot be read is never written over: the
/// add is refused in words and the file stays byte for byte.
#[test]
fn adding_a_reference_never_writes_over_an_unreadable_library() {
    let mut r = Rig::new();
    r.open("paper.md", "# Paper\n");
    let library = r.paths.data_dir.join("references.json");
    std::fs::create_dir_all(&r.paths.data_dir).unwrap();
    // Years of references, with one damaged character.
    let damaged = "[{\"id\": \"dahl1988\", \"title\": \"Matilda\"},, ]";
    std::fs::write(&library, damaged).unwrap();
    let body =
        std::fs::read_to_string(Rig::fixtures().join("recorded/doi-nature12373.json")).unwrap();
    r.app.set_citation_client(Arc::new(move || {
        Box::new(textweaver_app::cite::RecordedClient::new().with(
            "https://doi.org/10.1038/nature12373",
            200,
            &body,
        ))
    }));
    r.act(ActionId::AddReference);
    r.send(Command::Answer(
        "https://doi.org/10.1038/nature12373".into(),
    ));
    r.wait();
    assert!(
        r.status()
            .contains("Could not read your library. The reference was not added."),
        "{}",
        r.status()
    );
    assert!(r.status().contains("references.json"), "{}", r.status());
    assert_eq!(std::fs::read_to_string(&library).unwrap(), damaged);
}

// Export and preview.

/// Wave 5, W5x: `y` and `n` answer "Open it? y or n" while a list is
/// shown, through the app's list model (the window and JSON-RPC send list
/// keys there), as the save list's letters choose at once. The list stays
/// open, and other letters still move in it.
#[test]
fn y_and_n_answer_open_it_while_a_list_is_shown() {
    let mut r = Rig::new();
    let path = r.open("essay.md", ESSAY);
    r.act(ActionId::ExportHtml);
    r.send(Command::Choose(0));
    r.send(Command::Answer(String::new()));
    r.wait();
    assert!(r.app.confirmation_pending());
    r.act(ActionId::Outline);
    assert!(r.app.list_model().is_some());
    r.send(Command::ListKey(textweaver_app::ListKey::Char('n')));
    assert!(!r.app.confirmation_pending());
    assert!(r.opened().is_empty());
    assert!(r.app.list_model().is_some(), "the list stays open");
    r.send(Command::ListKey(textweaver_app::ListKey::Escape));

    r.act(ActionId::ExportHtml);
    r.send(Command::Choose(0));
    r.send(Command::Answer(String::new()));
    // The first export is there: replaced after a yes.
    r.send(Command::Confirm(Confirm::Yes));
    r.wait();
    r.act(ActionId::Outline);
    // Another letter moves in the list; the question still waits.
    r.send(Command::ListKey(textweaver_app::ListKey::Char('m')));
    assert!(r.app.confirmation_pending());
    r.send(Command::ListKey(textweaver_app::ListKey::Char('Y')));
    assert!(!r.app.confirmation_pending());
    assert_eq!(
        r.opened(),
        [path.with_extension("html").display().to_string()]
    );
    assert!(r.app.list_model().is_some(), "the list stays open");
}

/// Export asks where, as Save as does (B1-q1): Enter takes the document's
/// name with the format's extension in its folder, and offers to open it.
#[test]
fn exports_ask_where_offering_the_documents_folder() {
    let mut r = Rig::new();
    let path = r.open("essay.md", ESSAY);
    for (action, ext) in [
        (ActionId::ExportHtml, "html"),
        (ActionId::ExportDocx, "docx"),
        (ActionId::ExportEpub, "epub"),
        (ActionId::ExportBrf, "brf"),
    ] {
        r.act(action);
        if action == ActionId::ExportHtml {
            // The theme question: the reading theme, first.
            r.send(Command::Choose(0));
        }
        let offered = path.with_extension(ext).display().to_string();
        assert!(
            r.status()
                .starts_with(&format!("Export as, Enter for {offered}")),
            "{}",
            r.status()
        );
        r.send(Command::Answer(String::new()));
        r.wait();
        let out = path.with_extension(ext);
        assert!(out.is_file(), "{}", out.display());
        // The question before the folder, for a 40-cell Braille display
        // (Wave 5, the Braille pass).
        assert!(
            r.status()
                .starts_with(&format!("Exported essay.{ext}. Open it? y or n. ")),
            "{}",
            r.status()
        );
        // Where the conversion report is, in words; it is beside the
        // export and names no folder.
        assert!(
            r.status()
                .ends_with(&format!("Report saved as essay.{ext}.report.md.")),
            "{}",
            r.status()
        );
        let report = std::fs::read_to_string(path.with_file_name(format!("essay.{ext}.report.md")))
            .expect("the report beside the export");
        assert!(
            report.starts_with("# Conversion report for essay.md\n"),
            "{report}"
        );
        let folder = path
            .parent()
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        assert!(!report.contains(&folder), "{report}");
        assert!(r.app.confirmation_pending());
        r.send(Command::Confirm(Confirm::No));
    }
    // The file is there now: replace it? No asks for another name, and a
    // name alone goes in the same folder with the format's extension.
    r.act(ActionId::ExportHtml);
    r.send(Command::Choose(0));
    r.send(Command::Answer(String::new()));
    assert!(
        r.status()
            .starts_with("essay.html already exists. Replace it? y or n"),
        "{}",
        r.status()
    );
    r.send(Command::Confirm(Confirm::No));
    r.send(Command::Answer("handout".into()));
    r.wait();
    assert!(path.with_file_name("handout.html").is_file());
    r.send(Command::Confirm(Confirm::No));
    // Never over the document itself.
    r.act(ActionId::ExportDocx);
    r.send(Command::Answer("essay.md".into()));
    assert!(
        r.status().contains("Not exported: that is"),
        "{}",
        r.status()
    );
    // Yes replaces it, and yes again opens it with the default program.
    r.act(ActionId::ExportHtml);
    r.send(Command::Choose(0));
    r.send(Command::Answer(String::new()));
    r.send(Command::Confirm(Confirm::Yes));
    r.wait();
    r.send(Command::Confirm(Confirm::Yes));
    assert_eq!(
        r.opened(),
        [path.with_extension("html").display().to_string()]
    );
    // In edit mode the live text is exported, saved or not.
    r.act(ActionId::ToggleEditMode);
    r.go("Intro");
    r.type_text("Unsaved words. ");
    r.act(ActionId::ExportHtml);
    r.send(Command::Choose(0));
    r.send(Command::Answer(String::new()));
    r.send(Command::Confirm(Confirm::Yes));
    r.wait();
    r.send(Command::Confirm(Confirm::No));
    let html = std::fs::read_to_string(path.with_extension("html")).unwrap();
    assert!(html.contains("Unsaved words."), "{html}");
    assert!(r.app.is_dirty());
}

#[test]
fn preview_opens_the_browser_and_saving_rewrites_it() {
    let mut r = Rig::new();
    r.open(
        "math.md",
        "# Math\n\nThe area is $\\pi r^2$.\n\n![A cat](cat.png)\n",
    );
    r.act(ActionId::PreviewInBrowser);
    r.send(Command::Choose(0));
    // The session's first preview says what will happen, from "Browser
    // preview follows" (off by default).
    assert!(
        r.said
            .any("Preview opens in your browser. Press F5 there after each save."),
        "{:?}",
        r.said.all()
    );
    r.wait();
    let opened = r.opened();
    assert_eq!(opened.len(), 1, "{opened:?}");
    assert!(opened[0].ends_with("math.html"), "{opened:?}");
    let page = std::fs::read_to_string(&opened[0]).unwrap();
    assert!(page.contains("<math"), "MathML: {page}");
    assert!(page.contains("<base href=\"file://"), "{page}");
    // Saving in edit mode writes it again, without opening another tab.
    r.act(ActionId::ToggleEditMode);
    r.go("The area");
    r.type_text("Note: ");
    r.act(ActionId::Save);
    r.wait();
    assert_eq!(r.opened().len(), 1);
    let page = std::fs::read_to_string(&opened[0]).unwrap();
    assert!(page.contains("Note: The area"), "{page}");
    // The owner's decision: say it, and do not reload by itself.
    assert!(
        r.said.any("Preview updated. Press F5 in the browser."),
        "{:?}",
        r.said.all()
    );
    // Later previews in the session do not explain again.
    r.said.clear();
    r.act(ActionId::PreviewInBrowser);
    r.send(Command::Choose(0));
    assert!(r.said.any("Writing the preview."), "{:?}", r.said.all());
    assert!(!r.said.any("Preview opens"), "{:?}", r.said.all());
    r.wait();
}

/// `[preview] follow` ("Browser preview follows"): on save, the page comes
/// from a server on 127.0.0.1 with a secret path, and a save sends a
/// reload naming the heading nearest the caret; on typing, a pause in
/// typing does too; off stops the server.
#[test]
fn preview_follow_serves_the_page_and_reloads_after_saves_and_typing() {
    use std::io::{BufRead, BufReader, Read, Write};
    use textweaver_app::store::PreviewFollow;
    let mut r = Rig::new();
    r.open(
        "live.md",
        "# Intro\n\nFirst part.\n\n## Methods\n\nWe measured.\n\n## Results\n\nIt worked.\n",
    );
    r.act(ActionId::CyclePreviewFollow);
    assert_eq!(r.app.settings().preview.follow, PreviewFollow::Save);
    assert!(
        r.status().starts_with("Browser preview follows each save"),
        "{}",
        r.status()
    );
    r.act(ActionId::PreviewInBrowser);
    r.send(Command::Choose(0));
    assert!(
        r.said
            .any("Preview opens in your browser and reloads after each save."),
        "{:?}",
        r.said.all()
    );
    r.wait();
    let opened = r.opened();
    assert_eq!(opened.len(), 1, "{opened:?}");
    let url = opened[0].clone();
    assert!(url.starts_with("http://127.0.0.1:"), "{url}");
    let rest = url.trim_start_matches("http://");
    let (host, path) = rest.split_once('/').unwrap();
    let addr: std::net::SocketAddr = host.parse().unwrap();
    let get = |p: &str| {
        let mut c = std::net::TcpStream::connect(addr).unwrap();
        c.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        write!(c, "GET {p} HTTP/1.1\r\n\r\n").unwrap();
        let mut out = String::new();
        let _ = c.read_to_string(&mut out);
        out
    };
    let page = get(&format!("/{path}"));
    assert!(page.contains("<h2 id=\"methods\""), "{page}");
    assert!(get("/nottheright/").starts_with("HTTP/1.1 404"));
    // A page listens for reloads.
    let mut events = std::net::TcpStream::connect(addr).unwrap();
    events
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    write!(events, "GET /{path}events HTTP/1.1\r\n\r\n").unwrap();
    let mut reader = BufReader::new(events);
    let mut line = String::new();
    while !line.starts_with("retry:") {
        line.clear();
        reader.read_line(&mut line).unwrap();
    }
    // Edit under Methods and save: the page is told to reload there.
    r.act(ActionId::ToggleEditMode);
    r.go("We measured");
    r.type_text("Then ");
    r.act(ActionId::Save);
    r.wait();
    let mut next_event = || {
        let mut event = String::new();
        loop {
            line.clear();
            if reader.read_line(&mut line).unwrap() == 0 {
                break;
            }
            if line.trim().is_empty() {
                if event.is_empty() {
                    continue;
                }
                break;
            }
            event.push_str(&line);
        }
        event
    };
    assert_eq!(
        next_event(),
        "event: reload\ndata: methods\n",
        "{:?}",
        r.said.all()
    );
    assert!(r.said.any("Preview updated."));
    assert!(!r.said.any("Press F5"), "{:?}", r.said.all());
    // Typing: a pause in typing reloads it too, without a save.
    r.act(ActionId::CyclePreviewFollow);
    assert_eq!(r.app.settings().preview.follow, PreviewFollow::Typing);
    assert!(
        r.status()
            .starts_with("Browser preview follows your typing"),
        "{}",
        r.status()
    );
    r.type_text("again ");
    r.pause();
    r.wait();
    r.pause();
    assert_eq!(next_event(), "event: reload\ndata: methods\n");
    assert!(r.app.is_dirty());
    // Off: the server stops.
    r.act(ActionId::CyclePreviewFollow);
    assert_eq!(r.app.settings().preview.follow, PreviewFollow::Off);
    assert!(
        r.status().starts_with("Browser preview follows nothing"),
        "{}",
        r.status()
    );
    let refused = std::net::TcpStream::connect_timeout(&addr, Duration::from_millis(300))
        .and_then(|mut c| {
            write!(c, "GET /{path} HTTP/1.1\r\n\r\n")?;
            c.set_read_timeout(Some(Duration::from_millis(500)))?;
            let mut b = [0u8; 1];
            c.read(&mut b)
        })
        .map_or(true, |n| n == 0);
    assert!(refused, "the server still answers");
}

/// Security L2: a preview is cleaned of a document's scripts and unsafe
/// HTML, says so once, and is served with a content security policy and
/// only the files a page loads; a document in a trusted folder keeps its
/// raw HTML.
#[test]
fn preview_leaves_out_raw_html_unless_the_folder_is_trusted() {
    use std::io::{Read, Write};
    use textweaver_app::store::PreviewFollow;
    let mut r = Rig::new();
    let text = "# Notes\n\nA <b>bold</b> word.\n\n<script>fetch('notes.txt')</script>\n\n<p onclick=\"steal()\">Click</p>\n";
    let path = r.open("notes.md", text);
    std::fs::write(r.dir.join("notes.txt"), "private").unwrap();
    r.act(ActionId::PreviewInBrowser);
    r.send(Command::Choose(0));
    r.wait();
    let page = std::fs::read_to_string(&r.opened()[0]).unwrap();
    assert!(!page.contains("fetch("), "{page}");
    assert!(!page.contains("onclick"), "{page}");
    assert!(page.contains("<b>bold</b>"), "{page}");
    let notice = "Raw HTML left out of the preview. Trusted folders are in Settings.";
    assert!(r.said.any(notice), "{:?}", r.said.all());
    // Said once for the document.
    r.said.clear();
    r.act(ActionId::PreviewInBrowser);
    r.send(Command::Choose(0));
    r.wait();
    assert!(!r.said.any("Raw HTML"), "{:?}", r.said.all());
    // Served: the policy, and none of the document's other files.
    let _ = r
        .app
        .update_settings(|s| s.preview.follow = PreviewFollow::Save);
    r.act(ActionId::PreviewInBrowser);
    r.send(Command::Choose(0));
    r.wait();
    let url = r.opened().last().unwrap().clone();
    let rest = url.trim_start_matches("http://");
    let (host, tok) = rest.split_once('/').unwrap();
    let addr: std::net::SocketAddr = host.parse().unwrap();
    let get = |p: &str| {
        let mut c = std::net::TcpStream::connect(addr).unwrap();
        c.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        write!(c, "GET {p} HTTP/1.1\r\n\r\n").unwrap();
        let mut out = String::new();
        let _ = c.read_to_string(&mut out);
        out
    };
    let served = get(&format!("/{tok}"));
    assert!(
        served.contains("Content-Security-Policy: default-src 'self'; script-src 'nonce-"),
        "{served}"
    );
    assert!(!served.contains("fetch("), "{served}");
    assert!(get(&format!("/{tok}files/notes.txt")).starts_with("HTTP/1.1 404"));
    // A trusted folder keeps the raw HTML, without the notice.
    let folder = path.parent().unwrap().to_owned();
    let _ = r.app.update_settings(|s| {
        s.preview.follow = PreviewFollow::Off;
        s.preview.trusted_folders = vec![folder];
    });
    r.said.clear();
    r.act(ActionId::PreviewInBrowser);
    r.send(Command::Choose(0));
    r.wait();
    let page = std::fs::read_to_string(r.opened().last().unwrap()).unwrap();
    assert!(page.contains("fetch('notes.txt')"), "{page}");
    assert!(page.contains("onclick"), "{page}");
    assert!(!r.said.any("Raw HTML"), "{:?}", r.said.all());
}

/// The text from the caret, a few characters of it.
fn at_caret(r: &Rig, n: usize) -> String {
    let s = r.app.session().unwrap();
    let t = s.doc.text().to_string();
    t.chars().skip(s.cursor.0).take(n).collect()
}

/// `toggle_preview` (B1-p2): in edit mode the source is replaced by the
/// reading view at the same place, read-only, and back; coming back
/// without moving restores the caret exactly; editing commands go back
/// to the source first.
#[test]
fn preview_in_edit_mode_shows_the_reading_view_at_the_same_place() {
    let mut r = Rig::new();
    r.open(
        "view.md",
        "# Title\n\nSome **bold** words here.\n\n- one item\n- two items\n",
    );
    r.act(ActionId::TogglePreview);
    assert!(
        r.said.any("Preview works in edit mode."),
        "{:?}",
        r.said.all()
    );
    r.act(ActionId::ToggleEditMode);
    r.go("words here");
    let source_caret = r.app.session().unwrap().cursor;
    r.act(ActionId::TogglePreview);
    assert_eq!(r.app.mode(), Mode::Browse);
    assert!(r.app.is_editing(), "still in edit mode");
    assert!(!r.text().contains("**"), "{}", r.text());
    assert_eq!(at_caret(&r, 10), "words here");
    assert!(r.said.any("Preview, read-only"), "{:?}", r.said.all());
    // Read-only: typing says so and changes nothing.
    r.send(Command::Insert("x".into()));
    assert!(r.said.any("Preview is read-only."), "{:?}", r.said.all());
    assert!(!r.app.is_dirty());
    // Back without moving: exactly where the caret was.
    r.act(ActionId::TogglePreview);
    assert_eq!(r.app.mode(), Mode::Edit);
    assert!(r.text().contains("**bold**"));
    assert_eq!(r.app.session().unwrap().cursor, source_caret);
    // Inside markup: shown on the nearest text, and back exactly.
    r.go("*bold");
    let inside = r.app.session().unwrap().cursor;
    r.act(ActionId::TogglePreview);
    assert_eq!(at_caret(&r, 4), "bold");
    r.act(ActionId::TogglePreview);
    assert_eq!(r.app.session().unwrap().cursor, inside);
    // Moved in the preview: back at the same text in the source.
    r.go("one item");
    r.act(ActionId::TogglePreview);
    r.go("two items");
    r.act(ActionId::TogglePreview);
    assert_eq!(at_caret(&r, 9), "two items");
    // An edit shows in the preview; Save goes back to the source first.
    r.type_text("new ");
    r.act(ActionId::TogglePreview);
    assert!(r.text().contains("new "), "{}", r.text());
    r.act(ActionId::Save);
    r.wait();
    assert_eq!(r.app.mode(), Mode::Edit);
    assert!(r.text().contains("- "), "{}", r.text());
    assert!(!r.app.is_dirty());
}

// Spelling.

#[test]
fn misspellings_are_found_spelled_suggested_and_learned() {
    let mut r = Rig::new();
    r.open(
        "spell.md",
        "This is a tset of the sytem. `fnord` and https://exmaple.org stay.\n\nQwertyson wrote it.\n",
    );
    r.act(ActionId::ToggleEditMode);
    r.act(ActionId::DocumentStart);
    r.act(ActionId::NextMisspelling);
    assert_eq!(r.status(), "tset. t s e t.");
    let sel = r.app.edit_session().unwrap().editor().unwrap().selection();
    assert_eq!(
        r.text()
            .chars()
            .skip(sel.range().start.0)
            .take(4)
            .collect::<String>(),
        "tset"
    );
    let effects = r.act(ActionId::SpellingSuggestions);
    let items = list_items(&effects);
    assert!(items.contains(&"test".to_owned()), "{items:?}");
    assert_eq!(items.last().map(String::as_str), Some("Leave it as it is"));
    let i = items.iter().position(|x| x == "test").unwrap();
    r.send(Command::Choose(i));
    assert!(
        r.text().starts_with("This is a test of the sytem."),
        "{}",
        r.text()
    );
    r.act(ActionId::NextMisspelling);
    assert_eq!(r.status(), "sytem. s y t e m.");
    r.act(ActionId::NextMisspelling);
    assert!(r.status().starts_with("Qwertyson."), "{}", r.status());
    // Add it to the word list: it is not found again, and the list is saved.
    let effects = r.act(ActionId::SpellingSuggestions);
    let items = list_items(&effects);
    let add = items
        .iter()
        .position(|x| x.starts_with("Add Qwertyson"))
        .unwrap();
    r.send(Command::Choose(add));
    let words = std::fs::read_to_string(r.paths.data_dir.join("words.txt")).unwrap();
    assert_eq!(words, "qwertyson\n");
    r.act(ActionId::PreviousMisspelling);
    assert_eq!(r.status(), "sytem. s y t e m.");
    // Saving counts what is left, on a helper thread (Wave 3).
    r.act(ActionId::Save);
    assert!(
        r.app
            .wait_for_spell_count(std::time::Duration::from_secs(30))
    );
    assert!(r.said.any("1 possible misspelling."), "{:?}", r.said.all());
    // Reading mode finds them too, and skips the code span.
    r.act(ActionId::ToggleEditMode);
    r.act(ActionId::DocumentStart);
    r.act(ActionId::NextMisspelling);
    assert_eq!(r.status(), "sytem. s y t e m.");
    r.act(ActionId::NextMisspelling);
    assert!(
        r.status().starts_with("No more misspelling"),
        "{}",
        r.status()
    );
}

// Tables.

#[test]
fn tables_move_by_row_and_cell_with_their_headers() {
    let mut r = Rig::new();
    r.open("essay.md", ESSAY);
    r.act(ActionId::NextTable);
    r.act(ActionId::TableNextRow);
    assert_eq!(r.status(), "Row 2, Name: Ada");
    r.act(ActionId::TableNextColumn);
    assert_eq!(r.status(), "Age: 36");
    r.act(ActionId::TableNextColumn);
    assert_eq!(r.status(), "End of row.");
    r.act(ActionId::TableNextRow);
    assert_eq!(r.status(), "Row 3, Age: 41");
    r.act(ActionId::TableNextRow);
    assert_eq!(r.status(), "End of table.");
    r.act(ActionId::SayPosition);
    assert!(
        r.status().contains("Table, row 3 of 3, column 2 of 2."),
        "{}",
        r.status()
    );
    r.act(ActionId::TablePreviousRow);
    r.act(ActionId::TablePreviousRow);
    assert_eq!(r.status(), "Header row, Age");
    r.act(ActionId::TablePreviousColumn);
    assert_eq!(r.status(), "Name");
    // The same keys work on the source table while editing.
    r.act(ActionId::ToggleEditMode);
    r.go("| Ada");
    r.act(ActionId::TableNextColumn);
    assert_eq!(r.status(), "Age: 36");
    r.act(ActionId::DocumentStart);
    r.act(ActionId::TableNextRow);
    assert_eq!(r.status(), "Not in a table.");
}

// Links and footnotes.

#[test]
fn links_open_local_files_and_come_back() {
    let mut r = Rig::new();
    std::fs::write(
        r.dir.join("b.md"),
        "# B\n\nFirst.\n\n## Part two\n\nSecond part.\n",
    )
    .unwrap();
    r.open(
        "a.md",
        "# A\n\nSee [the other](b.md#part-two) and [up](#a) and [web](https://example.org) and [[b]].\n",
    );
    r.go("the other");
    r.act(ActionId::FollowLink);
    assert!(
        r.status().starts_with("Opened B, at Part two. Back: "),
        "{}",
        r.status()
    );
    assert_eq!(r.app.session().unwrap().title, "B");
    assert_eq!(r.at_cursor(8), "Part two");
    r.act(ActionId::HistoryBack);
    assert!(r.status().starts_with("Back in A: "), "{}", r.status());
    assert_eq!(r.at_cursor(9), "the other");
    // A link to a heading here.
    r.go("up");
    r.act(ActionId::FollowLink);
    assert_eq!(r.at_cursor(1), "A");
    // A web link asks first.
    r.go("web");
    r.act(ActionId::FollowLink);
    assert_eq!(r.status(), "Open web link? y or n. https://example.org");
    r.send(Command::Confirm(Confirm::Yes));
    assert_eq!(r.opened(), ["https://example.org"]);
    // A wiki link finds b.md by name.
    r.go("b.");
    r.act(ActionId::FollowLink);
    assert_eq!(r.app.session().unwrap().title, "B");
    // Nothing here.
    r.act(ActionId::DocumentStart);
    r.act(ActionId::FollowLink);
    assert_eq!(r.status(), "No link or footnote at the cursor.");
}

/// Two linked guides, as the quick start links to the keyboard reference.
fn linked_guides(r: &mut Rig) -> PathBuf {
    std::fs::write(
        r.dir.join("keyboard.md"),
        "# Keyboard reference

All the keys.

## Reading mode

Keys to read.

## Edit mode

Keys to edit.
",
    )
    .unwrap();
    r.open(
        "quickstart.md",
        "# Quick start

Read the [keys](keyboard.md#edit-mode) and the [missing guide](gone.md) and [whole guide](keyboard.md).
",
    )
}

/// Enter in reading mode (Activate) follows a link, as in a screen
/// reader's browse mode: to a heading in another document, saying where it
/// arrived; to a document's start; to a heading here. A missing file says
/// so and stays; a web link asks first, as before.
#[test]
fn enter_on_a_link_follows_it() {
    let mut r = Rig::new();
    linked_guides(&mut r);
    r.go("keys");
    r.act(ActionId::Activate);
    assert_eq!(r.app.session().unwrap().title, "Keyboard reference");
    assert_eq!(r.at_cursor(9), "Edit mode");
    assert_eq!(
        r.status(),
        "Opened Keyboard reference, at Edit mode. Back: Alt+Left or Backspace."
    );
    r.act(ActionId::HistoryBack);
    assert_eq!(r.app.session().unwrap().title, "Quick start");
    assert!(
        r.status().starts_with("Back in Quick start: keys"),
        "{}",
        r.status()
    );
    // A link without a heading opens the document at its start.
    r.go("whole guide");
    r.act(ActionId::Activate);
    assert_eq!(r.app.session().unwrap().title, "Keyboard reference");
    assert_eq!(r.cursor(), CharPos(0));
    assert!(
        r.status().starts_with("Opened Keyboard reference. Back: "),
        "{}",
        r.status()
    );
    r.act(ActionId::HistoryBack);
    // A missing file: said with its path, and the document stays.
    r.go("missing guide");
    r.act(ActionId::Activate);
    assert_eq!(r.app.session().unwrap().title, "Quick start");
    assert_eq!(r.status(), "The link goes to gone.md, which was not found.");
    // Off a link, Enter reads from the cursor as before.
    r.act(ActionId::DocumentStart);
    r.act(ActionId::Activate);
    assert_eq!(r.app.session().unwrap().title, "Quick start");
    assert_ne!(r.status(), "No link or footnote at the cursor.");
}

#[test]
fn a_missing_heading_opens_the_document_at_its_start_and_says_so() {
    let mut r = Rig::new();
    std::fs::write(
        r.dir.join("b.md"),
        "# B

Text.
",
    )
    .unwrap();
    r.open(
        "a.md",
        "# A

See [b](b.md#nowhere).
",
    );
    r.go("b.");
    r.act(ActionId::FollowLink);
    assert_eq!(r.app.session().unwrap().title, "B");
    assert_eq!(r.cursor(), CharPos(0));
    assert!(
        r.status()
            .starts_with("Opened B, at the start: no heading called nowhere."),
        "{}",
        r.status()
    );
}

#[test]
fn back_and_forward_cross_documents_after_moving_around() {
    let mut r = Rig::new();
    linked_guides(&mut r);
    r.go("keys");
    let link = r.cursor();
    r.act(ActionId::FollowLink);
    assert_eq!(r.at_cursor(9), "Edit mode");
    // A jump in the new guide, then back twice: the heading, then the link.
    r.act(ActionId::DocumentStart);
    r.act(ActionId::HistoryBack);
    assert_eq!(r.at_cursor(9), "Edit mode");
    r.act(ActionId::HistoryBack);
    assert_eq!(r.app.session().unwrap().title, "Quick start");
    assert_eq!(r.cursor(), link);
    // Forward reopens the guide where it was left.
    r.act(ActionId::HistoryForward);
    assert_eq!(r.app.session().unwrap().title, "Keyboard reference");
    assert_eq!(r.at_cursor(9), "Edit mode");
}

#[test]
fn a_link_followed_from_unsaved_edits_asks_then_arrives_at_the_heading() {
    let mut r = Rig::new();
    linked_guides(&mut r);
    r.act(ActionId::ToggleEditMode);
    r.go("Read the");
    r.type_text("Now ");
    r.go("keys");
    let effects = r.act(ActionId::FollowLink);
    assert!(
        matches!(effects.first(), Some(Effect::ShowList { .. })),
        "the unsaved-changes question: {effects:?}"
    );
    r.send(Command::Choose(1));
    assert_eq!(r.app.session().unwrap().title, "Keyboard reference");
    assert_eq!(r.at_cursor(9), "Edit mode");
    r.act(ActionId::HistoryBack);
    assert_eq!(r.app.session().unwrap().title, "Quick start");
}

/// Opening links safely (W8a, the R4 review's first finding): a web
/// address with `&` in it reaches the opener exactly as written (no shell
/// reads it), while a link with another scheme (`ms-msdt:`) is refused in
/// words, without the question, and never reaches the opener.
#[test]
fn links_open_only_web_and_mail_addresses_without_a_shell() {
    let mut r = Rig::new();
    r.open(
        "a.md",
        "# A\n\nSee [plain](https://example.org/page) and [amp](https://example.org/?q=1&calc) and [msdt](ms-msdt:-id) and [js](javascript:alert) here.\n",
    );
    r.go("plain");
    r.act(ActionId::FollowLink);
    r.send(Command::Confirm(Confirm::Yes));
    r.go("amp");
    r.act(ActionId::FollowLink);
    assert_eq!(
        r.status(),
        "Open web link? y or n. https://example.org/?q=1&calc"
    );
    r.send(Command::Confirm(Confirm::Yes));
    assert_eq!(
        r.opened(),
        ["https://example.org/page", "https://example.org/?q=1&calc"]
    );
    for (word, scheme) in [("msdt", "ms-msdt"), ("js", "javascript")] {
        r.said.clear();
        r.go(word);
        r.act(ActionId::FollowLink);
        let said = format!("Not opened: {scheme} link blocked.");
        assert!(r.said.any(&said), "{:?}", r.said.all());
        assert!(said.chars().count() <= 40, "{said}");
        assert!(!r.app.confirmation_pending(), "no question for {scheme}");
    }
    assert_eq!(r.opened().len(), 2, "nothing else reached the opener");
}

/// Security L5: a link to a file on another computer asks first, and
/// nothing looks for the file before the answer. None of these hosts
/// exists: a look would have said "which was not found" instead of
/// asking. No leaves it alone; any other key asks again.
#[test]
fn links_to_other_computers_ask_before_anything_looks() {
    let mut r = Rig::new();
    r.open(
        "a.md",
        "# A\n\nSee [share](//tw-no-host.invalid/share/notes.md) and [url](file://tw-no-host.invalid/share/notes.md#part) here.\n",
    );
    let sep = std::path::MAIN_SEPARATOR;
    for word in ["share", "url"] {
        r.said.clear();
        r.go(word);
        r.act(ActionId::FollowLink);
        let status = r.status();
        assert!(
            status.starts_with(
                "Open a file on another computer? y or n. Your sign-in may be sent to it. "
            ),
            "{status}"
        );
        assert!(
            status.contains(&format!(
                "{sep}{sep}tw-no-host.invalid{sep}share{sep}notes.md"
            )),
            "{status}"
        );
        assert!(r.app.confirmation_pending());
        assert!(!r.said.any("not found"), "{:?}", r.said.all());
        r.send(Command::Confirm(Confirm::Repeat));
        assert_eq!(r.status(), status);
        r.send(Command::Confirm(Confirm::No));
        assert!(r.said.any("Not opened."), "{:?}", r.said.all());
        assert!(!r.app.confirmation_pending());
        assert_eq!(r.app.session().unwrap().title, "A");
    }
    assert!(r.opened().is_empty());
}

#[test]
fn footnotes_go_to_their_note_and_back() {
    let mut r = Rig::new();
    // Read in place (the default), a footnote is said where it is.
    r.open(
        "inline.md",
        "Text.[^1] More words.\n\n[^1]: The note itself.\n",
    );
    r.go("(footnote");
    r.act(ActionId::FollowLink);
    assert_eq!(r.status(), "Footnote 1: (footnote: The note itself.)");
    // Deferred to the end, the reference goes to the note and back.
    r.app
        .update_settings(|s| {
            s.normalization.footnote_mode = textweaver_app::store::FootnoteMode::Deferred;
        })
        .unwrap();
    r.open(
        "notes.md",
        "Text.[^1] More words.\n\n[^1]: The note itself.\n",
    );
    r.go("[1]");
    r.act(ActionId::FollowLink);
    assert!(
        r.status().contains("Footnote 1: [1] The note itself."),
        "{}",
        r.status()
    );
    r.act(ActionId::FollowLink);
    assert!(
        r.status().starts_with("Back to footnote reference 1"),
        "{}",
        r.status()
    );
    assert_eq!(r.at_cursor(3), "[1]");
    // In the source too.
    r.act(ActionId::ToggleEditMode);
    r.go("[^1] More");
    r.act(ActionId::FollowLink);
    assert_eq!(r.at_cursor(5), "[^1]:");
    r.act(ActionId::FollowLink);
    assert_eq!(r.at_cursor(9), "[^1] More");
}

// Settings at run time.

#[test]
fn verbosity_and_punctuation_cycle_and_are_saved() {
    let mut r = Rig::new();
    r.open("a.md", "# A\n");
    r.act(ActionId::CycleVerbosity);
    assert_eq!(r.status(), "Verbosity: high.");
    r.act(ActionId::CycleVerbosity);
    assert_eq!(r.status(), "Verbosity: low.");
    r.act(ActionId::CyclePunctuation);
    assert_eq!(r.status(), "Punctuation: all.");
    let saved = std::fs::read_to_string(r.paths.settings_file()).unwrap();
    assert!(saved.contains("verbosity = \"low\""), "{saved}");
    assert!(saved.contains("punctuation = \"all\""), "{saved}");
}

// Notes.

#[test]
fn notes_export_as_a_study_sheet_grouped_by_heading() {
    let mut r = Rig::new();
    let path = r.open("essay.md", ESSAY);
    r.go("We measured");
    r.act(ActionId::AddNote);
    r.send(Command::Answer("Check the method #exam".into()));
    r.go("Intro");
    r.act(ActionId::HighlightSelection);
    r.act(ActionId::ExportStudySheet);
    let out = path.with_file_name("essay-study-sheet.md");
    let sheet = std::fs::read_to_string(&out).unwrap();
    assert!(sheet.starts_with("# Study sheet: Essay\n"), "{sheet}");
    let essay = sheet.find("## Essay").unwrap();
    let methods = sheet.find("### Methods").unwrap();
    assert!(essay < methods, "{sheet}");
    assert!(
        sheet.contains("- > Intro paragraph with bold words."),
        "{sheet}"
    );
    assert!(
        sheet
            .contains("- > We measured things carefully.\n\n  Check the method #exam (tags: exam)"),
        "{sheet}"
    );
    assert!(
        r.status()
            .contains("Study sheet with 1 note and 1 highlight"),
        "{}",
        r.status()
    );
    r.send(Command::Confirm(Confirm::Yes));
    assert_eq!(r.opened(), [out.display().to_string()]);
}

/// The highlight palette (B1-h1): a key per name, and each highlight said
/// by its name; the list leads with names, Space shows one name's, F2
/// gives another name; Collect writes one name's highlights; the study
/// sheet groups by name; the names are saved with the highlights.
#[test]
fn highlights_take_palette_names_and_are_filtered_and_collected() {
    use textweaver_app::{ListKey, NoteCommand};
    let mut r = Rig::new();
    let path = r.open("essay.md", ESSAY);
    r.go("Intro");
    r.act(ActionId::HighlightName2);
    assert!(
        r.said.any("Highlighted, define: Intro"),
        "{:?}",
        r.said.all()
    );
    r.go("We measured");
    r.act(ActionId::HighlightName1);
    r.go("first item");
    r.act(ActionId::HighlightName2);
    // A name the palette does not have.
    let mut four = serde_json::to_value(&r.app.settings().highlight.palette).unwrap();
    four.as_array_mut().unwrap().truncate(4);
    r.app.set_setting("highlight.palette", four).unwrap();
    r.act(ActionId::HighlightName5);
    assert!(
        r.status()
            .starts_with("No highlight name 5 in the palette."),
        "{}",
        r.status()
    );

    r.send(Command::Notes(NoteCommand::ListHighlights));
    let list = r.app.list_model().unwrap().clone();
    assert_eq!(list.items.len(), 3, "{:?}", list.items);
    assert!(
        list.items[0].starts_with("define: Intro"),
        "{:?}",
        list.items
    );
    assert!(
        list.items[1].starts_with("important: We measured"),
        "{:?}",
        list.items
    );
    r.send(Command::ListKey(ListKey::Char(' ')));
    let list = r.app.list_model().unwrap().clone();
    assert_eq!(list.title, "Highlights: define");
    assert_eq!(list.items.len(), 2, "{:?}", list.items);

    // F2 on the second gives it the third name.
    r.send(Command::ListKey(ListKey::Down));
    r.send(Command::ListKey(ListKey::Rename));
    let names = r.app.list_model().unwrap().clone();
    assert_eq!(names.title, "Highlight names");
    assert_eq!(names.items[0], "important, 1 highlight, underline, yellow");
    assert_eq!(
        names.items[1],
        "define, 2 highlights, double underline, green"
    );
    assert_eq!(names.items[2], "question, 0 highlights, brackets, cyan");
    r.send(Command::ListKey(ListKey::Down));
    r.send(Command::ListKey(ListKey::Down));
    r.said.clear();
    r.send(Command::ListKey(ListKey::Enter));
    assert!(
        r.said.any("Highlight changed to question: first item"),
        "{:?}",
        r.said.all()
    );
    r.send(Command::ListKey(ListKey::Escape));

    // Collect the one highlight still named define.
    r.act(ActionId::CollectHighlights);
    r.send(Command::ListKey(ListKey::Down));
    r.send(Command::ListKey(ListKey::Enter));
    let out = path.with_file_name("essay-highlights-define.md");
    let text = std::fs::read_to_string(&out).unwrap();
    assert!(
        text.starts_with("# Highlights named define: Essay\n"),
        "{text}"
    );
    assert!(
        text.contains("\n- Intro paragraph with bold words. (line "),
        "{text}"
    );
    assert!(!text.contains("first item"), "{text}");
    assert!(
        r.status()
            .starts_with("1 highlight named define saved as essay-highlights-define.md."),
        "{}",
        r.status()
    );
    r.send(Command::Confirm(Confirm::No));

    // The study sheet grouped by name, in the palette's order.
    r.act(ActionId::ExportStudySheetByName);
    let sheet =
        std::fs::read_to_string(path.with_file_name("essay-study-sheet-by-name.md")).unwrap();
    let important = sheet.find("\n## important\n").unwrap();
    let define = sheet.find("\n## define\n").unwrap();
    let question = sheet.find("\n## question\n").unwrap();
    assert!(important < define && define < question, "{sheet}");
    assert!(
        sheet.contains("- > We measured things carefully.\n\n  Under: Methods"),
        "{sheet}"
    );
    r.send(Command::Confirm(Confirm::No));

    // The names are saved with the highlights.
    let s = r.app.session().unwrap();
    let names: Vec<_> = s
        .highlights
        .iter()
        .map(|h| h.palette_name().unwrap_or_default().to_owned())
        .collect();
    assert_eq!(names, ["define", "important", "question"]);
}

/// The self-test (B1-s1): the study sheet's note and highlight as prompts;
/// Enter reveals and says the answer, and the list stays on the prompt.
#[test]
fn the_self_test_asks_then_reveals_the_passage() {
    use textweaver_app::ListKey;
    let mut r = Rig::new();
    r.open("essay.md", ESSAY);
    r.go("We measured");
    r.act(ActionId::AddNote);
    r.send(Command::Answer("How was it measured?".into()));
    r.go("Intro");
    r.act(ActionId::HighlightSelection);
    r.said.clear();
    r.act(ActionId::SelfTest);
    assert!(
        r.said.any("Self-test, 2 prompts. Enter shows each answer."),
        "{:?}",
        r.said.all()
    );
    let list = r.app.list_model().unwrap().clone();
    assert_eq!(list.title, "Self-test: Essay");
    assert_eq!(
        list.items,
        [
            "What did you highlight in Essay?",
            "How was it measured? (in Methods)"
        ]
    );
    r.send(Command::ListKey(ListKey::Down));
    r.said.clear();
    r.send(Command::ListKey(ListKey::Enter));
    assert!(
        r.said.any("Answer: We measured things carefully."),
        "{:?}",
        r.said.all()
    );
    // Said once: the row is not read again after the answer.
    assert_eq!(r.said.all().len(), 1, "{:?}", r.said.all());
    let list = r.app.list_model().unwrap();
    assert_eq!(list.selected, 1);
    assert_eq!(
        list.items[1],
        "How was it measured? (in Methods) Answer: We measured things carefully."
    );
    assert_eq!(list.items[0], "What did you highlight in Essay?");
    // The frontend is told the change was said, so the graphical version
    // does not let a screen reader say the row's new name as well.
    assert!(list.change_said, "the reveal was said");
    r.send(Command::ListKey(ListKey::Up));
    assert!(!r.app.list_model().unwrap().change_said, "a move is not");
}

/// Study cards (B1-f1): a note and its heading become cards; the session
/// asks, reveals, takes grades in words with 1 to 4, reverses a question
/// card, and stores each grade; the Cards list goes to a card's source.
#[test]
fn cards_are_made_studied_and_graded() {
    use textweaver_app::ListKey;
    let mut r = Rig::new();
    r.open("essay.md", ESSAY);
    r.act(ActionId::StudyCards);
    assert!(r.status().starts_with("No cards yet."), "{}", r.status());
    r.go("We measured");
    r.act(ActionId::AddNote);
    r.send(Command::Answer("How was it measured?".into()));
    r.act(ActionId::MakeCards);
    assert_eq!(r.status(), "Cards made: 2 new, 2 in all.");
    r.act(ActionId::MakeCards);
    assert_eq!(r.status(), "No new cards. 2 cards in all.");
    r.said.clear();
    r.act(ActionId::StudyCards);
    assert!(
        r.said.any(
            "Due today: 0 cards, 2 new. Study cards, 2 cards. Enter shows each answer, 1 to 4 grade it. Space to answer aloud."
        ),
        "{:?}",
        r.said.all()
    );
    let list = r.app.list_model().unwrap().clone();
    assert_eq!(list.title, "Study cards: Essay");
    assert_eq!(
        list.items,
        [
            "What does \u{201c}Methods\u{201d} say?",
            "How was it measured?"
        ]
    );
    r.send(Command::ListKey(ListKey::Enter));
    assert!(r.said.any("Answer: We measured things carefully."));
    r.said.clear();
    r.send(Command::ListKey(ListKey::Char('3')));
    assert_eq!(
        r.said.all(),
        ["Good, next tomorrow. Card 2 of 2. Question: How was it measured?"]
    );
    assert_eq!(r.app.list_model().unwrap().selected, 1);
    r.send(Command::ListKey(ListKey::Char('r')));
    assert!(
        r.said
            .any("Reversed. Question: We measured things carefully.")
    );
    r.send(Command::ListKey(ListKey::Char('1')));
    assert!(
        r.said
            .any("Again, next tomorrow. Done: all 2 cards graded.")
    );
    assert!(r.app.list_model().is_none());
    // Nothing is due until tomorrow: every card is asked ahead.
    r.said.clear();
    r.act(ActionId::StudyCards);
    assert!(
        r.said.any("Nothing due today; the next card is due tomorrow. Studying every card ahead. Study cards, 2 cards."),
        "{:?}",
        r.said.all()
    );
    r.send(Command::ListKey(ListKey::Escape));
    // The grades are stored with their times, and the direction kept.
    let dir = r.paths.cards_dir();
    let files: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(Result::ok)
        .collect();
    assert_eq!(files.len(), 1);
    let deck: textweaver_store::CardDeck =
        serde_json::from_str(&std::fs::read_to_string(files[0].path()).unwrap()).unwrap();
    let grades: Vec<Vec<&str>> = deck
        .cards
        .iter()
        .map(|c| c.reviews.iter().map(|g| g.grade.as_str()).collect())
        .collect();
    assert_eq!(grades, [vec!["good"], vec!["again"]]);
    assert!(deck.cards[1].reversed);
    assert!(deck.cards[1].reviews[0].ts > 0);
    // The Cards list, and Enter on a card's source.
    r.act(ActionId::ListCards);
    let items = r.app.list_model().unwrap().items.clone();
    assert_eq!(
        items[0],
        "Recall: What does \u{201c}Methods\u{201d} say?, last graded Good, next tomorrow"
    );
    r.act(ActionId::SkipNextHeading);
    r.act(ActionId::ListCards);
    r.send(Command::ListKey(ListKey::Down));
    r.send(Command::ListKey(ListKey::Enter));
    assert_eq!(r.at_cursor(11), "We measured");
}

/// A grade from the palette, with the session's list closed, grades the
/// card the reader was on and opens the list again on the next one.
#[test]
fn a_grade_from_the_palette_reopens_the_session() {
    use textweaver_app::ListKey;
    let mut r = Rig::new();
    r.open("essay.md", ESSAY);
    r.go("We measured");
    r.act(ActionId::AddNote);
    r.send(Command::Answer("How was it measured?".into()));
    r.act(ActionId::GradeGood);
    assert!(
        r.status().starts_with("No study session."),
        "{}",
        r.status()
    );
    r.act(ActionId::MakeCards);
    r.act(ActionId::StudyCards);
    r.send(Command::ListKey(ListKey::Escape));
    assert!(r.app.list_model().is_none());
    r.said.clear();
    r.act(ActionId::GradeGood);
    assert!(
        r.said.any("Good, next tomorrow. Study cards, card 2 of 2."),
        "{:?}",
        r.said.all()
    );
    assert_eq!(r.app.list_model().unwrap().selected, 1);
}

/// `c` in the highlights list makes a cloze card from the highlight.
#[test]
fn a_highlight_becomes_a_cloze_card_from_its_list() {
    use textweaver_app::ListKey;
    let mut r = Rig::new();
    r.open("essay.md", ESSAY);
    r.go("Intro paragraph");
    r.send(Command::Select(CharRange::new(
        r.cursor(),
        r.cursor().saturating_add(5),
    )));
    r.act(ActionId::HighlightSelection);
    r.send(Command::Notes(textweaver_app::NoteCommand::ListHighlights));
    assert!(r.app.list_model().is_some());
    r.send(Command::ListKey(ListKey::Char('c')));
    assert_eq!(r.status(), "Card made: blank paragraph with bold words.");
    assert!(r.app.list_model().is_some(), "the list stays");
}

#[test]
fn the_self_test_says_when_there_is_nothing_to_test() {
    let mut r = Rig::new();
    r.open("essay.md", ESSAY);
    r.act(ActionId::SelfTest);
    assert!(r.app.list_model().is_none());
    assert_eq!(
        r.status(),
        "No notes or highlights to test. Add a note or highlight first."
    );
}

#[test]
fn a_note_is_signalled_while_reading_and_on_word_moves() {
    let tmp = tempfile::tempdir().unwrap();
    let said = Said::default();
    let (speech, _log) = textweaver_app::testing::recording_service().unwrap();
    let mut app = App::new(AppConfig {
        speech,
        announcer: Box::new(said.clone()),
        self_voicing: true,
        backend_name: "test-recording".into(),
        ..AppConfig::for_tests()
    });
    app.open_document(
        textweaver_app::text::Document::from_plain_text(
            "First sentence here. Second one has a note. Third.",
        ),
        textweaver_app::store::DocKey::untitled(1),
        "T".into(),
    );
    app.dispatch(Command::GoTo(textweaver_app::text::GoTo::Char(CharPos(21))));
    app.dispatch(Command::Action(ActionId::AddNote));
    app.dispatch(Command::Answer("Remember this".into()));
    app.dispatch(Command::Action(ActionId::DocumentStart));
    said.clear();
    app.dispatch(Command::Action(ActionId::ReadFromCursor));
    let deadline = Instant::now() + Duration::from_secs(10);
    while !said.any("Note: Remember this") && Instant::now() < deadline {
        app.wait_for_speech_thread();
        app.poll_speech();
    }
    assert!(said.any("Note: Remember this"), "{:?}", said.all());
    // Once per note.
    let n = said
        .all()
        .iter()
        .filter(|s| s.contains("Note: Remember"))
        .count();
    assert_eq!(n, 1);
    // A word move into the passage says so.
    app.dispatch(Command::Action(ActionId::Stop));
    app.dispatch(Command::Action(ActionId::DocumentStart));
    for _ in 0..3 {
        app.dispatch(Command::Action(ActionId::CaretNextWord));
    }
    assert_eq!(app.status_text(), "Second. Has a note: Remember this");
    app.dispatch(Command::Action(ActionId::CaretNextWord));
    assert_eq!(app.status_text(), "one");
    drop(tmp);
}

// Listening to the rendered text.

#[test]
fn listening_to_the_rendered_text_reads_no_markup_and_highlights_the_source() {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("r.md");
    std::fs::write(&file, "# Title\n\nSome **bold** and [a link](x.md) here.\n").unwrap();
    let (speech, log) = textweaver_app::testing::recording_service().unwrap();
    let mut app = App::new(AppConfig {
        speech,
        paths: Some(Paths::under(&tmp.path().join("home"))),
        backend_name: "test-recording".into(),
        ..AppConfig::for_tests()
    });
    app.open(&file).unwrap();
    app.dispatch(Command::Action(ActionId::ToggleEditMode));
    app.dispatch(Command::Action(ActionId::DocumentStart));
    app.dispatch(Command::Action(ActionId::ListenRendered));
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        app.wait_for_speech_thread();
        app.poll_speech();
        if app.playback() == textweaver_app::Playback::Idle || Instant::now() > deadline {
            break;
        }
    }
    let texts = log.texts().join(" ");
    assert!(texts.contains("Some bold and a link here"), "{texts}");
    assert!(!texts.contains("**") && !texts.contains("x.md"), "{texts}");
    // The highlight followed in the source: every range is on words there.
    let s = app.session().unwrap();
    let words: Vec<String> = app.spoken_log().iter().map(|r| s.doc.slice(*r)).collect();
    assert!(words.contains(&"bold".to_owned()), "{words:?}");
    assert!(words.contains(&"link".to_owned()), "{words:?}");
    assert_eq!(app.mode(), Mode::Edit);
}

// Find and replace, one at a time.

#[test]
fn replace_one_at_a_time_with_skip_case_and_all() {
    let mut r = Rig::new();
    r.open("cats.md", "cat Cat cat cat dog\n");
    r.act(ActionId::ToggleEditMode);
    r.act(ActionId::Replace);
    r.send(Command::Answer("cat".into()));
    let effects = r.send(Command::Answer("bird".into()));
    assert_eq!(
        list_title(&effects),
        "Match 1 of 4, line 1: cat becomes bird"
    );
    assert!(
        r.said.any("The line: cat Cat cat cat dog."),
        "{:?}",
        r.said.all()
    );
    assert_eq!(
        list_items(&effects),
        [
            "Replace this one",
            "Skip this one",
            "Replace all the rest",
            "Match case: off",
            "Whole words only: off",
            "Regular expression: off",
            "Across lines: off"
        ]
    );
    // r: replace this one.
    r.send(Command::Choose(0));
    assert_eq!(r.text(), "bird Cat cat cat dog\n");
    // c: match case; "Cat" no longer matches.
    let effects = r.send(Command::Choose(3));
    assert!(
        r.said.any("Match case on. 2 matches."),
        "{:?}",
        r.said.all()
    );
    assert!(
        list_title(&effects).starts_with("Match 1 of 2"),
        "{effects:?}"
    );
    // s: skip, then a: all the rest, after saying the count and asking.
    r.send(Command::Choose(1));
    r.send(Command::Choose(2));
    assert_eq!(r.status(), "Replace the 1 remaining match? y or n");
    assert!(r.app.confirmation_pending());
    r.send(Command::Confirm(Confirm::Yes));
    assert_eq!(r.text(), "bird Cat cat bird dog\n");
    assert_eq!(r.status(), "Replaced 2, skipped 1.");
    // Undo takes back the last step only.
    r.act(ActionId::Undo);
    assert_eq!(r.text(), "bird Cat cat cat dog\n");
    // Escape stops with the counts.
    r.act(ActionId::Replace);
    r.send(Command::Answer("dog".into()));
    r.send(Command::Answer("cow".into()));
    r.send(Command::Cancel);
    assert_eq!(r.status(), "Stopped. Replaced 0, skipped 0.");
}
/// Edit mode on `text`, with these search options.
fn editing_with(text: &str, opts: SearchOptions) -> Rig {
    let mut r = Rig::new();
    r.open("find.md", text);
    r.act(ActionId::ToggleEditMode);
    r.send(Command::SetSearchOptions(opts));
    r
}

fn regex() -> SearchOptions {
    SearchOptions {
        regex: true,
        ..SearchOptions::default()
    }
}

#[test]
fn regex_replace_fills_in_captures_and_replace_all_is_one_undo_step() {
    let mut r = Rig::new();
    r.open("dates.md", "On 2026-10-09 and 2025-01-02, $5.\n");
    r.act(ActionId::ToggleEditMode);
    // The search options list: x switches regular expressions on.
    let effects = r.act(ActionId::SearchOptions);
    assert_eq!(list_title(&effects), "Search options");
    assert_eq!(r.app.list_accelerator('x'), Some(2));
    let effects = r.send(Command::Choose(2));
    assert!(r.said.any("Regular expression: on"), "{:?}", r.said.all());
    assert_eq!(list_items(&effects)[2], "Regular expression: on");
    r.send(Command::Cancel);
    assert!(r.app.search_options().regex);
    // The prompt says the options that are on.
    r.act(ActionId::Replace);
    assert!(
        r.said.any("Options on: regular expression."),
        "{:?}",
        r.said.all()
    );
    r.send(Command::Answer(r"(?<y>\d{4})-(\d\d)-(\d\d)".into()));
    let effects = r.send(Command::Answer("$3/$2/${y}$$".into()));
    assert_eq!(
        list_title(&effects),
        "Match 1 of 2, line 1: 2026-10-09 becomes 09/10/2026$"
    );
    assert_eq!(
        r.app.replace_preview().as_deref(),
        Some("Match 1 of 2, line 1: 2026-10-09 becomes 09/10/2026$")
    );
    r.send(Command::Choose(2));
    assert_eq!(r.status(), "Replace all 2 remaining matches? y or n");
    r.send(Command::Confirm(Confirm::Yes));
    assert_eq!(r.text(), "On 09/10/2026$ and 02/01/2025$, $5.\n");
    assert_eq!(r.status(), "Replaced 2 matches.");
    // One undo step for all of them.
    r.act(ActionId::Undo);
    assert_eq!(r.text(), "On 2026-10-09 and 2025-01-02, $5.\n");
}

#[test]
fn replace_all_declined_goes_back_to_the_match() {
    let mut r = editing_with("a a a\n", SearchOptions::default());
    r.act(ActionId::Replace);
    r.send(Command::Answer("a".into()));
    r.send(Command::Answer(String::new()));
    assert!(
        r.said.any("Match 1 of 3, line 1: a is removed"),
        "{:?}",
        r.said.all()
    );
    r.send(Command::Choose(2));
    let effects = r.send(Command::Confirm(Confirm::No));
    assert!(r.said.any("Nothing replaced."), "{:?}", r.said.all());
    assert!(
        list_title(&effects).starts_with("Match 1 of 3"),
        "{effects:?}"
    );
    assert_eq!(r.text(), "a a a\n");
}

#[test]
fn invalid_patterns_are_said_with_where_they_fail() {
    let mut r = editing_with("ab(cd\n", regex());
    r.act(ActionId::Replace);
    let effects = r.send(Command::Answer("ab(cd".into()));
    assert_eq!(
        r.status(),
        "Error: Invalid pattern at character 3: unclosed group."
    );
    assert!(list_items(&effects).is_empty(), "{effects:?}");
    assert_eq!(
        r.app.search_pattern_problem("x(").as_deref(),
        Some("Invalid pattern at character 2: unclosed group.")
    );
    assert_eq!(r.app.search_pattern_problem("x(y)"), None);
    // Find says the same, and so does a `/pattern/` with the option off.
    r.send(Command::Find("ab(".into()));
    assert_eq!(
        r.status(),
        "Error: Invalid pattern at character 3: unclosed group."
    );
    r.send(Command::SetSearchOptions(SearchOptions::default()));
    r.send(Command::Find("/a[b/".into()));
    assert!(
        r.status()
            .starts_with("Error: Invalid pattern at character 2:"),
        "{}",
        r.status()
    );
    // Plain text with the same characters finds it; switching x on in the
    // loop is refused in words, and the option stays off.
    r.act(ActionId::Replace);
    r.send(Command::Answer("ab(".into()));
    r.send(Command::Answer("X".into()));
    let effects = r.send(Command::Choose(5));
    assert!(
        r.said.any("unclosed group. The option is unchanged."),
        "{:?}",
        r.said.all()
    );
    assert_eq!(list_items(&effects)[5], "Regular expression: off");
    r.send(Command::Choose(0));
    assert_eq!(r.text(), "Xcd\n");
}

#[test]
fn match_case_and_whole_words_work_with_regex() {
    let opts = SearchOptions {
        match_case: true,
        whole_words: true,
        ..regex()
    };
    let mut r = editing_with("Cat cot catalog cut\n", opts);
    r.send(Command::StartReplace {
        find: "c.t".into(),
        with: "dog".into(),
    });
    assert_eq!(
        r.app.replace_preview().as_deref(),
        Some("Match 1 of 2, line 1: cot becomes dog")
    );
    r.send(Command::ReplaceStep(ReplaceStep::Skip));
    r.send(Command::ReplaceStep(ReplaceStep::Replace));
    assert_eq!(r.text(), "Cat cot catalog dog\n");
    assert_eq!(r.status(), "Replaced 1, skipped 1.");
    assert_eq!(r.app.replace_preview(), None);
    // Both texts joined the prompts' history.
    assert_eq!(
        r.app.prompt_history(PromptPurpose::ReplaceWith),
        ["dog".to_owned()]
    );
}

#[test]
fn across_lines_lets_a_match_run_on() {
    let opts = SearchOptions {
        across_lines: true,
        ..regex()
    };
    let mut r = editing_with("end of one\nstart of two\n", opts);
    r.send(Command::StartReplace {
        find: "one.start".into(),
        with: "one, start".into(),
    });
    r.send(Command::ReplaceStep(ReplaceStep::Replace));
    assert_eq!(r.text(), "end of one, start of two\n");
    // In the loop, l switches it off and counts again.
    r.act(ActionId::Replace);
    r.send(Command::Answer("of.".into()));
    r.send(Command::Answer("x".into()));
    r.send(Command::Choose(6));
    assert!(
        r.said.any("Across lines off. 2 matches."),
        "{:?}",
        r.said.all()
    );
}

#[test]
fn match_lines_keep_their_meaning_in_forty_cells() {
    let long = "a".repeat(60);
    let mut r = editing_with(&format!("{long}\n"), SearchOptions::default());
    r.act(ActionId::Replace);
    r.send(Command::Answer(long.clone()));
    let effects = r.send(Command::Answer("b".repeat(60)));
    let title = list_title(&effects);
    assert!(title.starts_with("Match 1 of 1, line 1: aaaa"), "{title}");
    // The number and line come first, and the change is shortened so the
    // whole line fits two lines of a 40-cell display.
    assert!(title.find(':').unwrap() < 40, "{title}");
    assert!(title.chars().count() <= 80, "{title}");
    assert!(title.contains(" becomes bbbb"), "{title}");
}

#[test]
fn find_and_replace_share_their_history_and_options() {
    let mut r = Rig::new();
    r.open("h.md", "Colour and colour\n");
    r.send(Command::SetSearchOptions(SearchOptions {
        match_case: true,
        ..SearchOptions::default()
    }));
    r.act(ActionId::Find);
    assert!(
        r.said.any("Find. Options on: match case."),
        "{:?}",
        r.said.all()
    );
    for c in "colour".chars() {
        r.send(Command::PromptKey(PromptKey::Char(c)));
    }
    r.send(Command::PromptKey(PromptKey::Enter));
    // Match case on: only the second one.
    assert!(r.said.any("1 of 1"), "{:?}", r.said.all());
    r.act(ActionId::ToggleEditMode);
    r.act(ActionId::Replace);
    r.send(Command::PromptKey(PromptKey::Up));
    assert_eq!(r.app.prompt_model().unwrap().text(), "colour");
}

// Templates.

#[test]
fn a_new_document_from_a_template_has_front_matter_and_references() {
    let mut r = Rig::new();
    let dir = r.paths.config_dir.join("templates");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("Lab report.md"),
        "# {{title}}\n\nBy {{author}}, {{date}}.\n",
    )
    .unwrap();
    let effects = r.act(ActionId::NewFromTemplate);
    assert_eq!(
        list_items(&effects),
        ["Essay", "Report", "Notes", "Lab report, your template"]
    );
    let effects = r.send(Command::Choose(0));
    assert!(matches!(
        effects.first(),
        Some(Effect::Prompt {
            purpose: textweaver_app::PromptPurpose::TemplateTitle,
            ..
        })
    ));
    r.send(Command::Answer("On Bees".into()));
    assert_eq!(r.app.mode(), Mode::Edit);
    assert!(r.app.is_dirty());
    let date = textweaver_app::local_date();
    let text = r.text();
    assert!(
        text.starts_with(&format!(
            "---\ntitle: \"On Bees\"\nauthor: \"\"\ndate: {date}\n---\n\n# On Bees\n\n## Introduction\n"
        )),
        "{text}"
    );
    assert!(text.ends_with("## References\n"), "{text}");
    assert!(
        r.status().contains(&format!("Dated {date}.")),
        "{}",
        r.status()
    );
    // The caret is where the writing starts: under Introduction.
    let head = r
        .app
        .edit_session()
        .unwrap()
        .editor()
        .unwrap()
        .selection()
        .head;
    let before: String = text.chars().take(head.0).collect();
    assert!(before.ends_with("## Introduction\n\n"), "{before:?}");
    // The outline sees its headings at once.
    let effects = r.act(ActionId::Outline);
    assert_eq!(list_items(&effects).len(), 5);
    // A user template, while editing: asks about the unsaved one first.
    r.send(Command::Cancel);
    let effects = r.act(ActionId::NewFromTemplate);
    assert!(
        list_title(&effects).starts_with("Save changes to"),
        "{effects:?}"
    );
    r.send(Command::Choose(1));
    let effects = r.send(Command::Choose(3));
    assert!(matches!(effects.first(), Some(Effect::Prompt { .. })));
    r.send(Command::Answer(String::new()));
    assert!(
        r.text().starts_with(&format!("# Untitled\n\nBy , {date}.")),
        "{}",
        r.text()
    );
    let _ = Path::new("");
}

// Large documents: the structure comes from a background parse at open,
// typing drops the markers, and commands that need them parse again.

#[test]
fn large_markdown_is_parsed_in_the_background_and_after_typing() {
    let mut r = Rig::new();
    let mut text = String::new();
    let mut n = 0;
    while text.len() < 400 * 1024 {
        n += 1;
        text.push_str(&format!(
            "## Section {n}\n\nSome *words* here and [a link](x{n}.md) in paragraph {n}.\n\n"
        ));
    }
    r.open("big.md", &text);
    r.go("Section 500\n");
    r.act(ActionId::ToggleEditMode);
    assert_eq!(r.at_cursor(11), "Section 500");
    r.act(ActionId::SkipNextHeading);
    assert_eq!(r.at_cursor(11), "Section 501");
    // Typing a heading: found at once by the next heading command.
    r.send(Command::MoveCaret {
        by: textweaver_app::CaretMove::DocumentEdge,
        direction: textweaver_app::core::Direction::Backward,
        extend: false,
    });
    r.type_text("## Preface\n\n");
    r.act(ActionId::DocumentStart);
    r.act(ActionId::SkipNextHeading);
    assert_eq!(r.at_cursor(7), "Preface");
    r.act(ActionId::SkipNextHeading);
    assert_eq!(r.at_cursor(9), "Section 1");
    // After a pause the background parse lands; the outline has the edit.
    r.type_text("New ");
    r.pause();
    assert!(r.app.wait_for_structure(Duration::from_secs(30)));
    let effects = r.act(ActionId::Outline);
    let items = list_items(&effects);
    assert_eq!(items[..2], ["Preface, level 2", "New Section 1, level 2"]);
}

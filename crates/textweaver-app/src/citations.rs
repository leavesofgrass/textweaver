//! Citations while writing and reading, on `textweaver-cite` (ADR-0019).
//!
//! - **Alt+C** (edit mode) inserts a citation: a list of the references in
//!   the folder's `references.json` and your library, filtered as you type;
//!   then a page or other locator ("12", "pp. 3-5", "chapter 2", or Enter
//!   for none); then `[@key, p. 12]` goes in at the caret, or joins the
//!   citation the caret is in (`[@a; @b]`). textweaver says what went in:
//!   "Inserted citation of Doe and Roe, 2020, page 12."
//! - **Alt+Shift+D** adds a reference by DOI or ISBN. The lookup runs on
//!   another thread (doi.org, Open Library; cached in the cache folder);
//!   the reference goes into the folder's library when the document's
//!   folder has one, else into yours.
//! - Palette: `insert_bibliography` (the formatted entries of every work
//!   cited, APA unless the front matter names a `csl` style),
//!   `check_citations` (`tw cite check`), and `import_references` (BibTeX,
//!   RIS, or CSL-JSON into your library).
//! - Reading: moving onto a citation by word, or asking for the link
//!   address there (Alt+Shift+K), says it in words: "Citation: Doe and
//!   Roe, 2020, On X, page 12."
//! - Continuous reading (and the sentence, paragraph, and status-line
//!   narration) follows `[reading] citations`: `off`, the default, skips
//!   a bracketed citation (an `Elided` span, so later highlights stay
//!   exact) and says only the authors of an in-text one, which is part of
//!   the sentence ("Doe and Roe argue"); `words` says each citation in
//!   words ("Doe and Roe, 2020, page 12", an `Expanded` span over the
//!   citation). Alt+Shift+Q (`toggle_citations`) switches and saves it,
//!   also while reading. Which `@` marks count as citations follows the
//!   renderer's rules for its default flavor
//!   ([`counts_as_citation`](textweaver_cite::pandoc::counts_as_citation)):
//!   a bracketed citation when one of its keys is in a library, an in-text
//!   one when all are; citations in code and math never count. A key no
//!   library has is read as the key.

use std::path::{Path, PathBuf};
use std::time::Duration;

// The authoring state names these through this module in every build.
pub(crate) use textweaver_cite::insert::PickerEntry;
use textweaver_cite::insert::{
    add_to_citation, announce_inserted, describe_citation, insertion_text, parse_locator,
    picker_entries,
};
use textweaver_cite::insert::{spoken_citation, spoken_citation_authors};
use textweaver_cite::pandoc::{
    Citation, CiteItem, citation_at, counts_as_citation, find_citations, write_citation,
};
use textweaver_cite::{
    CitationStyle, Formatter, Layered, Library, OutputFormat as CiteFormat, folder_library_path,
    user_library_path,
};
pub(crate) use textweaver_cite::{HttpClient, Reference};
use textweaver_core::{CharPos, CharRange, MarkerKind};
use textweaver_editor::Selection;
use textweaver_lexicon::args;
use textweaver_store::CitationReading;
use textweaver_text::{Document, InlineSpeech};

use crate::app::App;
use crate::authoring_state::{AuthoringList, Job};
use crate::command::{Effect, PromptPurpose};
use crate::text_util;

/// How long a DOI or ISBN lookup may take.
const LOOKUP_TIMEOUT: Duration = Duration::from_secs(15);

/// How long loaded libraries are reused for reading before they are read
/// again from disk.
const LIBRARY_CACHE: Duration = Duration::from_secs(60);

/// Libraries loaded for reading citations aloud.
#[derive(Debug)]
pub(crate) struct CachedLibraries {
    folder: Option<PathBuf>,
    loaded: std::time::Instant,
    libraries: (Option<Library>, Library),
}

/// How continuous reading says the citations of `text` (first char at
/// `base`) of `doc`: skipped or in words (`mode`), from the libraries
/// `layers`. Citations in code and math, and `@` marks that do not count
/// as citations, are left alone.
pub(crate) fn citation_speech(
    doc: &Document,
    base: CharPos,
    text: &str,
    mode: CitationReading,
    layers: &[&Library],
) -> Vec<InlineSpeech> {
    let found = find_citations(text);
    if found.is_empty() {
        return Vec::new();
    }
    let index = doc.marker_index();
    let source = Layered { layers };
    let known = |key: &str| layers.iter().any(|l| l.contains(key));
    let mut out = Vec::new();
    for c in found {
        let start = base.saturating_add(c.chars.start.0);
        let range = CharRange::new(start, base.saturating_add(c.chars.end.0));
        let in_code = [MarkerKind::Code, MarkerKind::Math]
            .iter()
            .any(|k| index.enclosing(*k, range.start).is_some());
        if in_code || !counts_as_citation(&c, known, false) {
            continue;
        }
        out.push(match (mode, c.narrative) {
            (CitationReading::Words, _) => InlineSpeech::say(range, spoken_citation(&c, &source)),
            (CitationReading::Off, true) => {
                InlineSpeech::say(range, spoken_citation_authors(&c, &source))
            }
            (CitationReading::Off, false) => {
                // "shown [@doe2020]." reads "shown." without the space.
                let before = c
                    .chars
                    .start
                    .0
                    .checked_sub(1)
                    .and_then(|i| text.chars().nth(i));
                let from = if before.is_some_and(|b| b == ' ' || b == '\t') {
                    range.start.saturating_sub(1)
                } else {
                    range.start
                };
                InlineSpeech::skip(CharRange::new(from, range.end))
            }
        });
    }
    out
}

/// The style named in Markdown front matter (`csl:` or
/// `citation-style:`), else APA.
fn front_matter_style(text: &str) -> String {
    let named = text.strip_prefix("---\n").and_then(|rest| {
        let end = rest.find("\n---")?;
        rest[..end].lines().find_map(|l| {
            let (k, v) = l.split_once(':')?;
            matches!(k.trim(), "csl" | "citation-style")
                .then(|| v.trim().trim_matches(|c| c == '"' || c == '\'').to_owned())
        })
    });
    named
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| textweaver_convert::citations::DEFAULT_STYLE.to_owned())
}

impl App {
    /// The document's folder, for its `references.json`.
    fn doc_folder(&self) -> Option<PathBuf> {
        let path = self
            .edit
            .as_ref()
            .and_then(|e| e.session.doc().path.clone())
            .or_else(|| self.session.as_ref().and_then(|s| s.doc.meta.path.clone()))?;
        path.parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map(Path::to_owned)
    }

    /// The user library's file, when state is kept.
    fn user_library_file(&self) -> Option<PathBuf> {
        self.paths.as_ref().map(|p| user_library_path(&p.data_dir))
    }

    /// Libraries for reading citations aloud, loaded once a minute at
    /// most (and again after a reference is added or imported).
    fn reading_libraries(&mut self) -> (Option<Library>, Library) {
        let folder = self.doc_folder();
        let fresh = self
            .authoring
            .cite_cache
            .as_ref()
            .is_some_and(|c| c.folder == folder && c.loaded.elapsed() < LIBRARY_CACHE);
        if !fresh {
            let libraries = self.libraries();
            self.authoring.cite_cache = Some(CachedLibraries {
                folder,
                loaded: std::time::Instant::now(),
                libraries,
            });
        }
        self.authoring
            .cite_cache
            .as_ref()
            .map(|c| c.libraries.clone())
            .unwrap_or_default()
    }

    /// How the citations in `range` of the open document are read aloud
    /// (`[reading] citations`), for the reading plan.
    pub(crate) fn citation_speech_in(&mut self, range: CharRange) -> Vec<InlineSpeech> {
        let Some(s) = self.session.as_ref() else {
            return Vec::new();
        };
        let range = range.clamp_to(s.doc.len_chars());
        let text = s.doc.slice(range);
        if !text.contains('@') {
            return Vec::new();
        }
        let mode = self.settings.reading.citations;
        let (folder, user) = self.reading_libraries();
        let layers: Vec<&Library> = folder.iter().chain(std::iter::once(&user)).collect();
        match self.session.as_ref() {
            Some(s) => citation_speech(&s.doc, range.start, &text, mode, &layers),
            None => Vec::new(),
        }
    }

    /// [`citation_speech_in`](Self::citation_speech_in) for another
    /// document (the rendered text while editing).
    pub(crate) fn citation_speech_of(
        &mut self,
        doc: &Document,
        range: CharRange,
    ) -> Vec<InlineSpeech> {
        let range = range.clamp_to(doc.len_chars());
        let text = doc.slice(range);
        if !text.contains('@') {
            return Vec::new();
        }
        let mode = self.settings.reading.citations;
        let (folder, user) = self.reading_libraries();
        let layers: Vec<&Library> = folder.iter().chain(std::iter::once(&user)).collect();
        citation_speech(doc, range.start, &text, mode, &layers)
    }

    /// Alt+Shift+Q: citations on or off in continuous reading, saved.
    /// While reading continuously, reading goes on from the word being
    /// read with the new setting, after the announcement.
    pub(crate) fn toggle_citations(&mut self) {
        let next = match self.settings.reading.citations {
            CitationReading::Off => CitationReading::Words,
            CitationReading::Words => CitationReading::Off,
        };
        self.settings.reading.citations = next;
        self.settings_dirty = true;
        let msg = self.msg(match next {
            CitationReading::Words => "citations-on",
            CitationReading::Off => "citations-off",
        });
        let continuous = self.playback == crate::Playback::Reading
            && self.reading == crate::playback::ReadKind::Continuous
            && self.route(textweaver_a11y::Channel::Reading).speak;
        let from = self.reading_position();
        match (continuous, from) {
            (true, Some(pos)) => {
                self.stop_speech();
                self.show(&msg);
                let Some(s) = self.session.as_ref() else {
                    return;
                };
                let start = crate::text_util::word_start(&s.doc, pos);
                let (end, doc_end) = (crate::playback::window_end(&s.doc, start), s.doc.end());
                if self.read_range_led(
                    CharRange::new(start, end),
                    crate::playback::ReadKind::Continuous,
                    Some(msg.as_str()),
                ) {
                    self.continue_from = (end < doc_end).then_some(end);
                } else {
                    self.tell(&msg);
                }
            }
            _ => self.tell(&msg),
        }
    }

    /// The folder library (when the document's folder has one) and the
    /// user library.
    fn libraries(&self) -> (Option<Library>, Library) {
        let folder = self
            .doc_folder()
            .map(|f| folder_library_path(&f))
            .filter(|p| p.is_file())
            .and_then(|p| match Library::load(&p) {
                Ok(l) => Some(l),
                Err(e) => {
                    log::warn!("cannot read {}: {e}", p.display());
                    None
                }
            });
        let user = self
            .user_library_file()
            .and_then(|p| Library::load(&p).ok())
            .unwrap_or_default();
        (folder, user)
    }

    /// Alt+C: the citation picker.
    pub(crate) fn insert_citation(&mut self) -> Vec<Effect> {
        if self.edit.is_none() {
            return self.not_editing("citation");
        }
        let (folder, user) = self.libraries();
        let entries = picker_entries(folder.as_ref(), &user);
        if entries.is_empty() {
            let add = self.keys(textweaver_keymap::ActionId::AddReference);
            let msg = self.msg_args("citations-library-empty", &args!["key" => add]);
            self.tell(&msg);
            return vec![Effect::Redraw];
        }
        let n = entries.len();
        self.authoring.filter.clear();
        let msg = self.msg_args("citations-picker-intro", &args!["n" => n]);
        self.tell(&msg);
        let shown = (0..n).collect();
        self.show_authoring_list(AuthoringList::Citations { entries, shown })
    }

    /// A reference was picked: ask for the locator.
    pub(crate) fn citation_chosen(&mut self, key: String) -> Vec<Effect> {
        self.authoring.citing = Some(key);
        self.prompt(PromptPurpose::CitationLocator)
    }

    /// The locator prompt's answer: inserts the citation.
    pub(crate) fn answer_locator(&mut self, text: &str) -> Vec<Effect> {
        let Some(key) = self.authoring.citing.take() else {
            return vec![Effect::Redraw];
        };
        let locator = if text.trim().is_empty() {
            None
        } else {
            match parse_locator(text) {
                Some(l) => Some(l),
                None => {
                    let msg = self.msg_args(
                        "citations-locator-unreadable",
                        &args!["text" => text.trim()],
                    );
                    self.error(&msg);
                    self.authoring.citing = Some(key);
                    let mut e = self.prompt(PromptPurpose::CitationLocator);
                    e.push(Effect::Redraw);
                    return e;
                }
            }
        };
        let Some(ed) = self.edit.as_ref().and_then(|e| e.session.editor()) else {
            return vec![Effect::Redraw];
        };
        let rope = ed.text();
        let caret = ed.selection().head;
        let line = rope.char_to_line(caret.0.min(rope.len_chars()));
        let line_start = rope.line_to_char(line);
        let line_text = rope.line(line).to_string();
        let existing = citation_at(&line_text, caret.0 - line_start);
        let (range, insert) = match existing {
            Some(c) if !c.narrative => {
                let r = CharRange::new(line_start + c.chars.start.0, line_start + c.chars.end.0);
                let text = match &locator {
                    None => add_to_citation(&c, &[key.as_str()]),
                    Some(l) => {
                        let mut items = c.items.clone();
                        if !items.iter().any(|i| i.key == key) {
                            items.push(CiteItem {
                                key: key.clone(),
                                locator: Some(l.clone()),
                                ..CiteItem::default()
                            });
                        }
                        write_citation(&items, false)
                    }
                };
                (r, text)
            }
            _ => {
                let before = (caret.0 > 0).then(|| rope.char(caret.0 - 1));
                let space = before.is_some_and(|c| !c.is_whitespace() && c != '(' && c != '[');
                let text = insertion_text(&[key.as_str()], locator.clone(), false);
                let text = if space { format!(" {text}") } else { text };
                (CharRange::empty(caret), text)
            }
        };
        let (folder, user) = self.libraries();
        let layers: Vec<&Library> = folder.iter().chain(std::iter::once(&user)).collect();
        let said = announce_inserted(
            &[key.as_str()],
            locator.as_ref(),
            &Layered { layers: &layers },
        );
        let Some(ed) = self.edit.as_mut().and_then(|e| e.session.editor_mut()) else {
            return vec![Effect::Redraw];
        };
        let before = ed.text().clone();
        ed.set_selection(Selection::new(range.start, range.end));
        match ed.insert_text(&insert) {
            Ok(o) => {
                self.after_edit(&before, &[o]);
                self.tell(&said);
            }
            Err(e) => {
                let msg =
                    self.msg_args("citations-insert-failed", &args!["error" => e.to_string()]);
                self.error(&msg);
            }
        }
        vec![Effect::Redraw]
    }

    /// Sets how reference lookups reach the network (tests give a
    /// recorded client).
    pub fn set_citation_client(&mut self, factory: crate::authoring_state::ClientFactory) {
        self.authoring.client = Some(factory);
    }

    /// The DOI or ISBN prompt's answer: looks it up on another thread.
    pub(crate) fn answer_identifier(&mut self, text: &str) -> Vec<Effect> {
        let input = text.trim().to_owned();
        if input.is_empty() {
            let msg = self.msg("common-cancelled");
            self.note(&msg);
            return vec![Effect::Redraw];
        }
        let id = match textweaver_cite::Identifier::parse(&input) {
            Ok(id) => id,
            Err(e) => {
                self.error(&format!("{e}"));
                return vec![Effect::Redraw];
            }
        };
        let factory = self.authoring.client.clone();
        let cache = self.paths.as_ref().map(|p| p.cache_dir.join("cite"));
        let (tx, rx) = std::sync::mpsc::channel();
        let what = id.describe();
        let wake = self.waker_slot();
        let spawned = std::thread::Builder::new()
            .name("tw-cite-lookup".into())
            .spawn(move || {
                let client: Box<dyn textweaver_cite::HttpClient> = match factory {
                    Some(f) => f(),
                    None => Box::new(textweaver_cite::UreqClient::new(LOOKUP_TIMEOUT)),
                };
                let mut lookup = textweaver_cite::Lookup::new(client.as_ref());
                if let Some(dir) = cache {
                    lookup = lookup.with_cache(textweaver_cite::Cache::new(dir));
                }
                let _ = tx.send(lookup.identifier(&id).map_err(|e| e.to_string()));
                wake.wake();
            });
        match spawned {
            Ok(_) => {
                self.authoring.jobs.push(Job::Lookup {
                    input: input.clone(),
                    rx,
                });
                let msg = self.msg_args("citations-looking-up", &args!["what" => what]);
                self.tell(&msg);
            }
            Err(e) => {
                let msg = self.msg_args(
                    "citations-lookup-not-started",
                    &args!["error" => e.to_string()],
                );
                self.error(&msg);
            }
        }
        vec![Effect::Redraw]
    }

    /// A DOI or ISBN lookup finished on its thread: adds the reference.
    pub(crate) fn lookup_finished(&mut self, input: &str, result: Result<Reference, String>) {
        let reference = match result {
            Ok(r) => r,
            Err(e) => {
                self.speech.earcon(textweaver_speech::Earcon::Error);
                let msg = self.msg_args(
                    "citations-lookup-failed",
                    &args!["input" => input, "error" => e],
                );
                self.error(&msg);
                return;
            }
        };
        let (folder, _) = self.libraries();
        let mut lib = match folder {
            Some(f) => f,
            None => match self.user_library_file() {
                // The user library is loaded here, not taken from
                // `libraries()`, which turns a file that cannot be read
                // into an empty library. Saving that would write over
                // every reference the file holds. A missing file is an
                // empty library; an unreadable one stops the add.
                Some(p) => match Library::load(&p) {
                    Ok(u) => u,
                    Err(e) => {
                        self.speech.earcon(textweaver_speech::Earcon::Error);
                        let msg = self.msg_args(
                            "citations-library-unreadable",
                            &args!["error" => e.to_string(), "file" => p.display().to_string()],
                        );
                        self.error(&msg);
                        return;
                    }
                },
                None => {
                    let msg = self.msg("citations-no-library-to-add-to");
                    self.error(&msg);
                    return;
                }
            },
        };
        self.authoring.cite_cache = None;
        let outcome = lib.add(reference);
        let label = lib
            .get(outcome.key())
            .map(Reference::label)
            .unwrap_or_default();
        if let Some(dir) = lib.path().and_then(Path::parent) {
            let _ = std::fs::create_dir_all(dir);
        }
        match lib.save() {
            Ok(()) => self.tell(&format!("{} {label}", outcome.announcement())),
            Err(e) => {
                let msg = self.msg_args(
                    "citations-library-save-failed",
                    &args!["error" => e.to_string()],
                );
                self.error(&msg);
            }
        }
    }

    /// The text to check or format: the live text while editing, else the
    /// document's.
    fn citation_text(&self) -> Option<String> {
        match self.edit.as_ref().and_then(|e| e.session.editor()) {
            Some(ed) => Some(ed.text().to_string()),
            None => self.session.as_ref().map(|s| s.doc.text().to_string()),
        }
    }

    /// The palette's `check_citations`.
    pub(crate) fn check_citations(&mut self) {
        let Some(text) = self.citation_text() else {
            return;
        };
        let user = self.user_library_file();
        let folder = self
            .doc_folder()
            .map(|f| folder_library_path(&f))
            .filter(|p| p.is_file());
        let Some(library) = folder.clone().or(user.clone()) else {
            let n = find_citations(&text).len();
            let msg = self.msg_args("citations-found-no-library", &args!["n" => n]);
            self.tell(&msg);
            return;
        };
        let offline = textweaver_cite::RecordedClient::new();
        let ctx = textweaver_cite::commands::Context {
            library,
            fallback: user.into_iter().collect(),
            cache_dir: None,
            client: &offline,
        };
        match textweaver_cite::commands::check(&ctx, &text) {
            Ok(msg) => self.tell(&msg),
            Err(e) => {
                let msg = self.msg_args("citations-check-failed", &args!["error" => e.to_string()]);
                self.error(&msg);
            }
        }
    }

    /// The import prompt's answer: merges the file into the user library.
    pub(crate) fn answer_import_references(&mut self, text: &str) -> Vec<Effect> {
        let file = text.trim().trim_matches('"');
        if file.is_empty() {
            let msg = self.msg("common-cancelled");
            self.note(&msg);
            return vec![Effect::Redraw];
        }
        let Some(library) = self.user_library_file() else {
            let msg = self.msg("citations-no-library-to-import-into");
            self.error(&msg);
            return vec![Effect::Redraw];
        };
        let mut path = PathBuf::from(file);
        if path.is_relative()
            && let Some(folder) = self.doc_folder()
            && folder.join(&path).is_file()
        {
            path = folder.join(path);
        }
        if let Some(dir) = library.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let offline = textweaver_cite::RecordedClient::new();
        let ctx = textweaver_cite::commands::Context {
            library,
            fallback: Vec::new(),
            cache_dir: None,
            client: &offline,
        };
        self.authoring.cite_cache = None;
        match textweaver_cite::commands::import(&ctx, &path) {
            Ok(msg) => self.tell(&msg),
            Err(e) => {
                let msg = self.msg_args(
                    "citations-import-failed",
                    &args!["file" => path.display().to_string(), "error" => e.to_string()],
                );
                self.error(&msg);
            }
        }
        vec![Effect::Redraw]
    }

    /// Formats the citations of `text` with `style`; `None` when it has
    /// none or the style cannot be used.
    fn format_citations(
        &mut self,
        text: &str,
        format: CiteFormat,
    ) -> Option<(Vec<Citation>, textweaver_cite::RenderedDocument, String)> {
        let cites = find_citations(text);
        if cites.is_empty() {
            return None;
        }
        let style_name = front_matter_style(text);
        let style = match CitationStyle::resolve(&style_name) {
            Ok(s) => s,
            Err(e) => {
                let msg = self.msg_args(
                    "citations-style-unusable",
                    &args!["style" => style_name.as_str(), "error" => e.to_string()],
                );
                self.error(&msg);
                return None;
            }
        };
        let (folder, user) = self.libraries();
        let layers: Vec<&Library> = folder.iter().chain(std::iter::once(&user)).collect();
        let fmt = Formatter::new(&style, format);
        match fmt.document(&cites, &Layered { layers: &layers }) {
            Ok(doc) => Some((cites, doc, style_name)),
            Err(e) => {
                let msg =
                    self.msg_args("citations-format-failed", &args!["error" => e.to_string()]);
                self.error(&msg);
                None
            }
        }
    }

    /// The palette's `insert_bibliography`: the entries of every work cited,
    /// formatted, at the caret.
    pub(crate) fn insert_bibliography(&mut self) -> Vec<Effect> {
        if self.edit.is_none() {
            return self.not_editing("bibliography");
        }
        let Some(text) = self.citation_text() else {
            return vec![Effect::Redraw];
        };
        let Some((_, doc, style)) = self.format_citations(&text, CiteFormat::Markdown) else {
            if find_citations(&text).is_empty() {
                let insert = self.keys(textweaver_keymap::ActionId::InsertCitation);
                let msg = self.msg_args("citations-none-yet", &args!["key" => insert]);
                self.tell(&msg);
            }
            return vec![Effect::Redraw];
        };
        if doc.bibliography.is_empty() {
            let msg = self.msg("citations-nothing-to-list");
            self.tell(&msg);
            return vec![Effect::Redraw];
        }
        let entries: Vec<String> = doc.bibliography.iter().map(|e| e.text.clone()).collect();
        let n = entries.len();
        let Some(ed) = self.edit.as_mut().and_then(|e| e.session.editor_mut()) else {
            return vec![Effect::Redraw];
        };
        let caret = ed.selection().head;
        let rope = ed.text();
        let at_line_start = caret.0 == 0 || rope.char(caret.0 - 1) == '\n';
        let lead = if at_line_start { "" } else { "\n\n" };
        let block = format!("{lead}{}\n", entries.join("\n\n"));
        let before = ed.text().clone();
        match ed.insert_text(&block) {
            Ok(o) => {
                self.after_edit(&before, &[o]);
                let inserted = self.msg_args(
                    "citations-bibliography-inserted",
                    &args!["n" => n, "style" => style.as_str()],
                );
                let msg = if doc.missing.is_empty() {
                    inserted
                } else {
                    let missing = self.msg_args(
                        "citations-not-in-library",
                        &args!["keys" => doc.missing.join(", ")],
                    );
                    format!("{inserted} {missing}")
                };
                self.tell(&msg);
            }
            Err(e) => {
                let msg = self.msg_args(
                    "citations-bibliography-insert-failed",
                    &args!["error" => e.to_string()],
                );
                self.error(&msg);
            }
        }
        vec![Effect::Redraw]
    }

    /// The citation at `pos`, in words, when there is one:
    /// "Citation: Doe and Roe, 2020, On X, page 12."
    pub(crate) fn citation_description_at(&self, pos: CharPos) -> Option<String> {
        let s = self.session.as_ref()?;
        let line = text_util::line_range(&s.doc, text_util::line_of(&s.doc, pos));
        let text = s.doc.slice(line);
        if !text.contains('@') {
            return None;
        }
        let c = citation_at(&text, pos.0.saturating_sub(line.start.0))?;
        let (folder, user) = self.libraries();
        let layers: Vec<&Library> = folder.iter().chain(std::iter::once(&user)).collect();
        Some(describe_citation(&c, &Layered { layers: &layers }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn styles_come_from_front_matter() {
        assert_eq!(front_matter_style("---\ncsl: ieee\n---\n\nText"), "ieee");
        assert_eq!(
            front_matter_style("---\ncitation-style: \"mla\"\n---\n"),
            "mla"
        );
        assert_eq!(front_matter_style("No front matter [@a]."), "apa");
    }
}

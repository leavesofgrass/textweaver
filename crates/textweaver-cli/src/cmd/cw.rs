//! `tw cw`: CW (Morse code) tools. `tw cw monitor` prints what a Morse key
//! adapter sends, MIDI messages and key presses and releases, in words
//! with the time each arrived, so the messages of an adapter can be
//! recorded once. It only prints: nothing is keyed, sent, or played.
//!
//! MIDI comes through the reader's MIDI inputs (textweaver_app::cw_midi,
//! the `cw-midi` feature, on in releases): on Windows through midir's
//! WinRT backend, which also lists Bluetooth LE MIDI devices such as the
//! N6ARA TinyMIDI; ALSA on Linux; CoreMIDI on macOS.
//! Keys come from the terminal: the Windows console reports releases; on
//! Linux and macOS only terminals with the kitty keyboard protocol
//! (kitty, foot, WezTerm, Alacritty) do, and the command says which.
//! Its first lines say what a press of the dit key and of the dah key
//! does in your settings, hold or tap (beta 8), and each press of a key
//! that taps is marked "tap".

use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use ratatui::crossterm::event::{
    self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, KeyboardEnhancementFlags,
    ModifierKeyCode, PopKeyboardEnhancementFlags, PushKeyboardEnhancementFlags,
};
use ratatui::crossterm::{execute, terminal};
use textweaver_app::cw_midi::{
    FailureKind, ListFailure, MidiChoice, MidiEvent, MidiInputs, MidiListener, MidiPort, MidiRole,
    MidiStatus, choice_from, is_known_adapter, name_key, resolve,
};
use textweaver_app::cw_source::KeyName;
use textweaver_app::store::{CwKeyAction, CwKeys, Settings};

/// Arguments for `tw cw`.
#[derive(clap::Args, Debug)]
pub struct Args {
    /// What to do.
    #[command(subcommand)]
    pub command: Command,
}

/// `tw cw` subcommands.
#[derive(clap::Subcommand, Debug)]
pub enum Command {
    /// Print MIDI messages and key presses and releases in words, with the
    /// time each arrived, until Escape (or for --seconds). For recording
    /// what a key adapter sends; nothing is played or sent.
    Monitor(MonitorArgs),
    /// List the MIDI inputs, each with its identity, and say which of them
    /// keying listens to. Only lists: nothing is opened.
    Ports(PortsArgs),
}

/// Arguments for `tw cw ports`.
#[derive(clap::Args, Debug)]
pub struct PortsArgs {
    /// Read settings from this directory (like `TEXTWEAVER_HOME`).
    #[arg(long, value_name = "DIR")]
    pub home: Option<PathBuf>,
}

/// Arguments for `tw cw monitor`.
#[derive(clap::Args, Debug)]
pub struct MonitorArgs {
    /// Listen to MIDI only, not to the keyboard.
    #[arg(long, conflicts_with = "no_midi")]
    pub no_keys: bool,
    /// Listen to the keyboard only, not to MIDI.
    #[arg(long)]
    pub no_midi: bool,
    /// Listen only to the MIDI input with this identity (as `tw cw ports`
    /// prints it), or else to the inputs whose name contains this text, in
    /// any case, such as "TinyMIDI" or "CTR2".
    #[arg(long, value_name = "TEXT")]
    pub port: Option<String>,
    /// Stop after this many seconds instead of waiting for Escape.
    #[arg(long, value_name = "N")]
    pub seconds: Option<u64>,
    /// Add each MIDI message's driver stamp, and how far it moved the
    /// message's time back from its arrival.
    #[arg(long)]
    pub stamps: bool,
    /// Read settings from this directory (like `TEXTWEAVER_HOME`), to mark
    /// the input your settings choose.
    #[arg(long, value_name = "DIR")]
    pub home: Option<PathBuf>,
}

/// Runs `tw cw`.
pub fn run(args: Args) -> anyhow::Result<()> {
    match args.command {
        Command::Monitor(a) => monitor(&a),
        Command::Ports(a) => list_midi(&a),
    }
}

/// Seconds since `start`, as "12.345 seconds".
fn at(start: Instant) -> String {
    format!("{:.3} seconds", start.elapsed().as_secs_f64())
}

/// `t` as seconds since `start`, as "12.345 seconds".
fn seconds_since(start: Instant, t: Instant) -> String {
    format!(
        "{:.3} seconds",
        t.saturating_duration_since(start).as_secs_f64()
    )
}

/// What the usual mappings make of MIDI note `note`: the TinyMIDI and the
/// CTR2 MIDI send dit on 20 and dah on 21 (the CTR2's straight key on 30
/// and PTT on 31); the Vail adapter sends straight key 0, dit 1, dah 2.
// Unused when the cw-midi feature is off (the lean app build).
#[cfg_attr(not(feature = "cw-midi"), allow(dead_code))]
fn usual_role(note: u8) -> Option<&'static str> {
    Some(match note {
        20 => "dit in the usual mapping",
        21 => "dah in the usual mapping",
        30 => "straight key in the CTR2 extended mapping",
        31 => "PTT in the CTR2 extended mapping",
        0 => "straight key in the Vail mapping",
        1 => "dit in the Vail mapping",
        2 => "dah in the Vail mapping",
        _ => return None,
    })
}

/// One MIDI message in words, meaning first.
// Unused when the cw-midi feature is off (the lean app build).
#[cfg_attr(not(feature = "cw-midi"), allow(dead_code))]
pub fn describe_midi(bytes: &[u8]) -> String {
    let hex = || {
        bytes
            .iter()
            .map(|b| format!("{b:02X}"))
            .collect::<Vec<_>>()
            .join(" ")
    };
    let Some(&status) = bytes.first() else {
        return "Empty MIDI message".into();
    };
    let channel = (status & 0x0F) + 1;
    let data = |i: usize| bytes.get(i).copied().unwrap_or(0);
    let role = |note: u8| usual_role(note).map_or(String::new(), |r| format!(" ({r})"));
    match status & 0xF0 {
        0x90 if data(2) > 0 => format!(
            "Note {} on{}, channel {channel}, velocity {}",
            data(1),
            role(data(1)),
            data(2)
        ),
        // Note on with velocity 0 is a note off.
        0x90 | 0x80 => format!(
            "Note {} off{}, channel {channel}, velocity {}",
            data(1),
            role(data(1)),
            data(2)
        ),
        0xB0 => format!(
            "Controller {} value {}, channel {channel}",
            data(1),
            data(2)
        ),
        0xC0 => format!("Program change {}, channel {channel}", data(1)),
        0xE0 => {
            let bend = i32::from(data(1)) | (i32::from(data(2)) << 7);
            format!("Pitch bend {}, channel {channel}", bend - 8192)
        }
        _ => format!("Other MIDI message, bytes {}", hex()),
    }
}

/// One key event in words, meaning first.
pub fn describe_key(k: &KeyEvent) -> String {
    let what = match k.code {
        KeyCode::Char(' ') => "Space".to_owned(),
        KeyCode::Char(c) => format!("{c} (character {:04X})", u32::from(c)),
        KeyCode::Modifier(m) => match m {
            ModifierKeyCode::LeftControl => "Left Control".into(),
            ModifierKeyCode::RightControl => "Right Control".into(),
            ModifierKeyCode::LeftShift => "Left Shift".into(),
            ModifierKeyCode::RightShift => "Right Shift".into(),
            ModifierKeyCode::LeftAlt => "Left Alt".into(),
            ModifierKeyCode::RightAlt => "Right Alt".into(),
            other => format!("{other:?}"),
        },
        other => format!("{other}"),
    };
    let kind = match k.kind {
        KeyEventKind::Press => "down",
        KeyEventKind::Release => "up",
        KeyEventKind::Repeat => "repeat",
    };
    let mut mods = Vec::new();
    if k.modifiers.contains(KeyModifiers::CONTROL) {
        mods.push("Control");
    }
    if k.modifiers.contains(KeyModifiers::ALT) {
        mods.push("Alt");
    }
    if k.modifiers.contains(KeyModifiers::SHIFT) {
        mods.push("Shift");
    }
    let held = if mods.is_empty() {
        String::new()
    } else {
        format!(", with {} held", mods.join(" and "))
    };
    format!("Key {what} {kind}{held}")
}

/// The line that says what a press of each Morse key does in `settings`,
/// meaning first: hold or tap.
pub fn key_action_line(settings: &Settings) -> String {
    let cw = &settings.speech.cw;
    if cw.keys_preset == CwKeys::Off {
        return "Key action: no keyboard keys key Morse code in your settings.".to_owned();
    }
    let word = |a: CwKeyAction| match a {
        CwKeyAction::Hold => "hold",
        CwKeyAction::Tap => "tap",
    };
    format!(
        "Key action: dit key {}, dah key {}.",
        word(cw.keys_dit_action),
        word(cw.keys_dah_action)
    )
}

/// A key event in words, marked "tap" when it is a press of a key in
/// `taps`.
pub fn describe_key_with(k: &KeyEvent, taps: &[KeyName]) -> String {
    let line = describe_key(k);
    let tapped = k.kind == KeyEventKind::Press
        && textweaver_tui::cw_terminal::key_name(k.code).is_some_and(|n| taps.contains(&n));
    if tapped { format!("{line}, tap") } else { line }
}

/// Puts the terminal back as it was when dropped.
struct RawMode {
    enhanced: bool,
}

impl Drop for RawMode {
    fn drop(&mut self) {
        if self.enhanced {
            let _ = execute!(std::io::stdout(), PopKeyboardEnhancementFlags);
        }
        let _ = terminal::disable_raw_mode();
    }
}

/// Prints `line` on its own line (raw mode needs the carriage return).
fn say(line: &str) {
    let mut out = std::io::stdout();
    let _ = write!(out, "{line}\r\n");
    let _ = out.flush();
}

fn monitor(args: &MonitorArgs) -> anyhow::Result<()> {
    let start = Instant::now();
    let (tx, rx) = channel::<String>();
    let _midi = if args.no_midi {
        None
    } else {
        Some(connect_midi(args, &tx, start)?)
    };
    let keys = !args.no_keys && std::io::IsTerminal::is_terminal(&std::io::stdin());
    if !args.no_keys && !keys {
        println!("Keys: not listening, because the input is not a terminal.");
    }
    // What a press of each Morse key does, and the keys that tap.
    let taps = if args.no_keys {
        Vec::new()
    } else {
        let (settings, message) = super::export_audio::load_settings(args.home.as_deref());
        if let Some(m) = message {
            eprintln!("{m}");
        }
        println!("{}", key_action_line(&settings));
        textweaver_app::cw_tap::tap_key_names(&settings)
    };
    let deadline = args.seconds.map(|s| start + Duration::from_secs(s));
    match deadline {
        Some(_) if keys => println!("Listening. Escape stops early."),
        Some(_) => println!("Listening."),
        None if keys => println!("Listening. Escape stops."),
        None => println!("Listening. Control+C stops."),
    }
    let _raw = if keys {
        terminal::enable_raw_mode()?;
        let enhanced = !cfg!(windows)
            && terminal::supports_keyboard_enhancement().unwrap_or(false)
            && execute!(
                std::io::stdout(),
                PushKeyboardEnhancementFlags(
                    KeyboardEnhancementFlags::REPORT_EVENT_TYPES
                        | KeyboardEnhancementFlags::REPORT_ALL_KEYS_AS_ESCAPE_CODES
                )
            )
            .is_ok();
        let guard = RawMode { enhanced };
        if cfg!(windows) {
            say("Keys: this console reports presses and releases.");
        } else if enhanced {
            say("Keys: this terminal reports presses and releases.");
        } else {
            say("Keys: this terminal reports presses only, never releases.");
        }
        Some(guard)
    } else {
        None
    };
    run_loop(&rx, keys, &taps, deadline, start)?;
    drop(_raw);
    println!("Stopped.");
    Ok(())
}

/// Prints MIDI lines as they come, and key events when `keys`, until
/// Escape, Control+C, or `deadline`.
fn run_loop(
    rx: &Receiver<String>,
    keys: bool,
    taps: &[KeyName],
    deadline: Option<Instant>,
    start: Instant,
) -> anyhow::Result<()> {
    loop {
        while let Ok(line) = rx.try_recv() {
            say(&line);
        }
        if deadline.is_some_and(|d| Instant::now() >= d) {
            return Ok(());
        }
        if !keys {
            std::thread::sleep(Duration::from_millis(5));
            continue;
        }
        if !event::poll(Duration::from_millis(5))? {
            continue;
        }
        if let Event::Key(k) = event::read()? {
            say(&format!(
                "{}, at {}",
                describe_key_with(&k, taps),
                at(start)
            ));
            let stop = k.kind == KeyEventKind::Press
                && (k.code == KeyCode::Esc
                    || (k.code == KeyCode::Char('c')
                        && k.modifiers.contains(KeyModifiers::CONTROL)));
            if stop {
                return Ok(());
            }
        }
    }
}

/// An identity as printed: the system's, or none for one textweaver made
/// from a name.
fn identity(p: &MidiPort) -> String {
    if p.id.starts_with("name:") || p.id.starts_with("name#") {
        "Id: none from the system".into()
    } else {
        format!("Id: {}", p.id)
    }
}

/// Names joined in words: "A", "A and B", "A, B and C".
fn joined(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// The name a choice is known by: the saved name, or the saved text.
fn choice_name(choice: &MidiChoice) -> String {
    match choice {
        MidiChoice::Chosen { id, name } if name.is_empty() => id.clone(),
        MidiChoice::Chosen { name, .. } => name.clone(),
        MidiChoice::Matching(text) => text.clone(),
        MidiChoice::Automatic | MidiChoice::Every | MidiChoice::Only(_) => String::new(),
    }
}

/// The lines `tw cw ports` prints: how many inputs; one line for each,
/// sorted by name, meaning first, with its identity last; and what keying
/// will do with `choice`, the settings' choice.
pub fn describe_ports(ports: &[MidiPort], choice: &MidiChoice) -> Vec<String> {
    let mut lines = Vec::new();
    if ports.is_empty() {
        lines.push("No MIDI inputs. Connect or pair the adapter, then try again.".to_owned());
    } else {
        lines.push(format!("MIDI inputs: {}.", ports.len()));
    }
    let mut sorted: Vec<&MidiPort> = ports.iter().collect();
    sorted.sort_by_cached_key(|p| (name_key(&p.name), p.id.clone()));
    let resolved = resolve(choice, ports, false);
    for p in &sorted {
        let mut line = p.name.clone();
        let same: Vec<&&MidiPort> = sorted
            .iter()
            .filter(|q| name_key(&q.name) == name_key(&p.name))
            .collect();
        if same.len() > 1 {
            let k = same.iter().position(|q| q.id == p.id).unwrap_or(0) + 1;
            line.push_str(&format!(", {k} of {}", same.len()));
        }
        if is_known_adapter(&p.name) {
            line.push_str(", a known key adapter");
        }
        let role = resolved
            .open
            .iter()
            .find(|(q, _)| q.id == p.id)
            .map(|(_, r)| *r);
        match role {
            Some(MidiRole::Chosen) => line.push_str(", chosen by your settings"),
            Some(MidiRole::ChosenByName) => {
                line.push_str(", chosen by your settings, found by name");
            }
            _ => {}
        }
        line.push_str(". ");
        line.push_str(&identity(p));
        lines.push(line);
    }
    let names = |role: MidiRole| -> Vec<String> {
        let mut seen: Vec<String> = Vec::new();
        for (p, r) in &resolved.open {
            if *r == role && !seen.contains(&p.name) {
                seen.push(p.name.clone());
            }
        }
        seen
    };
    let last = match (choice, &resolved.note) {
        (MidiChoice::Chosen { .. }, None) => {
            let mut found = names(MidiRole::Chosen);
            found.extend(names(MidiRole::ChosenByName));
            format!("Keying listens to {} only.", joined(&found))
        }
        (MidiChoice::Chosen { .. }, Some(textweaver_app::cw_midi::Unresolved::Ambiguous(n))) => {
            format!(
                "{n} inputs match {}, and none has the saved identity. Choose one in Settings, under Morse code.",
                choice_name(choice)
            )
        }
        (MidiChoice::Chosen { .. }, Some(_)) => format!(
            "Not connected: {}, which your settings choose. Keying waits for it.",
            choice_name(choice)
        ),
        (_, Some(_)) => "Automatic: keying will listen when an input is connected.".to_owned(),
        (_, None) => {
            let known = names(MidiRole::Known);
            match known.len() {
                0 => {
                    "Automatic: no known key adapter, so keying listens to every input.".to_owned()
                }
                1 => format!(
                    "Automatic: keying listens to {}, a known key adapter.",
                    known[0]
                ),
                _ => format!(
                    "Automatic: keying listens to {}, known key adapters.",
                    joined(&known)
                ),
            }
        }
    };
    lines.push(last);
    lines
}

/// One status as the monitor's line, meaning first. `port_text` is the
/// text given to `--port`, if any; only the `NoInputs` line uses it.
/// `by_settings` is what the settings would listen to among the inputs as
/// last listed; only the `Listening` line uses it, to mark an input in
/// words.
pub fn describe_status(
    status: &MidiStatus,
    port_text: Option<&str>,
    by_settings: &[(MidiPort, MidiRole)],
) -> String {
    let limit = textweaver_app::cw_midi::OPEN_LIMIT.as_secs();
    let text = |t: &str| t.trim().trim_end_matches('.').to_owned();
    match status {
        MidiStatus::Listening { port, .. } => {
            let mark = match by_settings.iter().find(|(p, _)| p.id == port.id) {
                Some((_, MidiRole::Chosen | MidiRole::ChosenByName)) => ", chosen by your settings",
                Some((_, MidiRole::Known)) => ", a known key adapter",
                _ => "",
            };
            format!("MIDI: listening to {}{mark}. {}", port.name, identity(port))
        }
        MidiStatus::Slow { port, .. } => {
            format!(
                "MIDI: no answer yet from {}. Waiting up to {limit} seconds.",
                port.name
            )
        }
        MidiStatus::Retrying { port, why, .. } => format!(
            "MIDI: will not open yet: {}. The system says: {}. Trying for up to {limit} seconds in all.",
            port.name,
            text(&why.text)
        ),
        MidiStatus::GaveUp { port, why, .. } => match why.kind {
            FailureKind::NoAnswer => format!(
                "MIDI: no answer in {limit} seconds from {}. It may be switched off or out of range. The monitor listens if it answers.",
                port.name
            ),
            FailureKind::WillNotOpen => format!(
                "MIDI: cannot open {}, after {limit} seconds. The system lists it but will not open it. The system says: {}.",
                port.name,
                text(&why.text)
            ),
            FailureKind::Gone | FailureKind::Other => format!(
                "MIDI: cannot open {}, after {limit} seconds. The system says: {}.",
                port.name,
                text(&why.text)
            ),
        },
        MidiStatus::Left { port, .. } => format!(
            "MIDI: disconnected: {}. The monitor listens again when it comes back.",
            port.name
        ),
        MidiStatus::NoInputs => match port_text {
            Some(t) => format!(
                "MIDI: no inputs named like {t}. The monitor listens when one is connected; tw cw ports lists them."
            ),
            None => "MIDI: no inputs. The monitor listens when one is connected.".to_owned(),
        },
        MidiStatus::ListFailed(ListFailure::Error(e)) => format!(
            "MIDI: cannot list inputs: {}. Trying again for {limit} seconds.",
            text(e)
        ),
        MidiStatus::ListFailed(ListFailure::NoAnswer) => {
            format!("MIDI: no answer when listing inputs. Trying again for {limit} seconds.")
        }
        MidiStatus::ListGaveUp(ListFailure::Error(e)) => {
            format!(
                "MIDI: cannot list inputs, after {limit} seconds: {}.",
                text(e)
            )
        }
        MidiStatus::ListGaveUp(ListFailure::NoAnswer) => {
            format!("MIDI: cannot list inputs: no answer in {limit} seconds.")
        }
        MidiStatus::Waiting { name } => format!("MIDI: not connected: {name}."),
        MidiStatus::Ambiguous { name, count } => format!("MIDI: {count} inputs match {name}."),
        MidiStatus::Narrowed { closed } => format!("MIDI: other inputs closed: {closed}."),
    }
}

fn list_midi(args: &PortsArgs) -> anyhow::Result<()> {
    let Some(inputs) = MidiInputs::system() else {
        println!("MIDI is not in this build of textweaver (the cw-midi feature).");
        return Ok(());
    };
    let (settings, message) = super::export_audio::load_settings(args.home.as_deref());
    if let Some(m) = message {
        eprintln!("{m}");
    }
    // Listing can block: it runs on a helper thread, with a limit.
    let (tx, rx) = channel();
    std::thread::Builder::new()
        .name("cw-midi-list".into())
        .spawn(move || {
            let _ = tx.send(inputs.ports());
        })?;
    let ports = match rx.recv_timeout(Duration::from_secs(10)) {
        Ok(listed) => listed.map_err(anyhow::Error::msg)?,
        Err(_) => anyhow::bail!(
            "The system gave no list of MIDI inputs in 10 seconds. Nothing was opened."
        ),
    };
    let mut lines = describe_ports(&ports, &choice_from(&settings.speech.cw));
    // MIDI off listens to no input: the last line says so, not what
    // automatic would choose.
    if settings.speech.cw.midi_off()
        && let Some(last) = lines.last_mut()
    {
        *last = "MIDI off in your settings: keying listens to no input.".to_owned();
    }
    for line in lines {
        println!("{line}");
    }
    Ok(())
}

/// Listens to every MIDI input (or, with `--port`, to the one with that
/// identity, or those whose name contains it) through the reader's MIDI
/// inputs (textweaver_app::cw_midi), watching for inputs that arrive or
/// leave. Each message goes to `tx` in words, as does each status. The
/// connections stay open until the listener is dropped.
fn connect_midi(
    args: &MonitorArgs,
    tx: &Sender<String>,
    start: Instant,
) -> anyhow::Result<MidiListener> {
    let Some(inputs) = MidiInputs::system() else {
        println!("MIDI: not in this build of textweaver (the cw-midi feature); keys only.");
        return Ok(MidiListener::none());
    };
    let (settings, message) = super::export_audio::load_settings(args.home.as_deref());
    if let Some(m) = message {
        eprintln!("{m}");
    }
    let by_settings = choice_from(&settings.speech.cw);
    let choice = match &args.port {
        Some(text) => MidiChoice::Matching(text.trim().to_owned()),
        None => MidiChoice::Every,
    };
    let (events, statuses) = (tx.clone(), tx.clone());
    let (stamps, port_text, listed) = (args.stamps, args.port.clone(), Arc::clone(&inputs));
    println!("MIDI: watching for inputs. Each says when it is listening.");
    inputs
        .listen(
            choice,
            move |e: &MidiEvent<'_>| {
                let mut line = format!(
                    "{}, at {}, from {}",
                    describe_midi(e.bytes),
                    seconds_since(start, e.at),
                    e.port.name
                );
                if stamps {
                    let back = e.arrived.saturating_duration_since(e.at);
                    line.push_str(&format!(
                        ", driver stamp {:.6} seconds, moved back {:.1} ms",
                        e.stamp_us as f64 / 1_000_000.0,
                        back.as_secs_f64() * 1000.0
                    ));
                }
                let _ = events.send(line);
            },
            move |s| {
                let marked = resolve(&by_settings, &listed.last_ports(), false).open;
                let _ = statuses.send(describe_status(&s, port_text.as_deref(), &marked));
            },
        )
        .map_err(anyhow::Error::msg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn midi_messages_are_said_in_words() {
        assert_eq!(
            describe_midi(&[0x90, 20, 127]),
            "Note 20 on (dit in the usual mapping), channel 1, velocity 127"
        );
        assert_eq!(
            describe_midi(&[0x90, 21, 0]),
            "Note 21 off (dah in the usual mapping), channel 1, velocity 0"
        );
        assert_eq!(
            describe_midi(&[0x81, 30, 64]),
            "Note 30 off (straight key in the CTR2 extended mapping), channel 2, velocity 64"
        );
        assert_eq!(
            describe_midi(&[0xB0, 100, 65]),
            "Controller 100 value 65, channel 1"
        );
        assert_eq!(
            describe_midi(&[0x90, 60, 1]),
            "Note 60 on, channel 1, velocity 1"
        );
        assert_eq!(describe_midi(&[0xF8]), "Other MIDI message, bytes F8");
        assert_eq!(describe_midi(&[]), "Empty MIDI message");
    }

    fn port(id: &str, name: &str) -> MidiPort {
        MidiPort {
            id: id.into(),
            name: name.into(),
        }
    }

    fn chosen(id: &str, name: &str) -> MidiChoice {
        MidiChoice::Chosen {
            id: id.into(),
            name: name.into(),
        }
    }

    #[test]
    fn ports_are_described_with_identity_and_choice() {
        let ports = [
            port("IDENTITY-3", "Volt 4"),
            port("IDENTITY-1", "CTR2-MIDI"),
            port("IDENTITY-2", "Seaboard Block M MCQ8 (Bluetooth MIDI IN)"),
        ];
        assert_eq!(
            describe_ports(&ports, &chosen("IDENTITY-1", "CTR2-MIDI")),
            [
                "MIDI inputs: 3.",
                "CTR2-MIDI, a known key adapter, chosen by your settings. Id: IDENTITY-1",
                "Seaboard Block M MCQ8 (Bluetooth MIDI IN). Id: IDENTITY-2",
                "Volt 4. Id: IDENTITY-3",
                "Keying listens to CTR2-MIDI only.",
            ]
        );
        let last = |ports: &[MidiPort], c: &MidiChoice| describe_ports(ports, c).pop().unwrap();
        assert_eq!(
            describe_ports(&ports, &chosen("OLD", "CTR2-MIDI"))[1],
            "CTR2-MIDI, a known key adapter, chosen by your settings, found by name. Id: IDENTITY-1"
        );
        assert_eq!(
            last(&ports, &chosen("GONE", "TinyMIDI")),
            "Not connected: TinyMIDI, which your settings choose. Keying waits for it."
        );
        let twins = [port("A", "CTR2-MIDI"), port("B", "CTR2-MIDI")];
        assert_eq!(
            last(&twins, &chosen("GONE", "CTR2-MIDI")),
            "2 inputs match CTR2-MIDI, and none has the saved identity. Choose one in Settings, under Morse code."
        );
        assert_eq!(
            last(&ports, &MidiChoice::Automatic),
            "Automatic: keying listens to CTR2-MIDI, a known key adapter."
        );
        let two = [port("A", "CTR2-MIDI"), port("B", "TinyMIDI")];
        assert_eq!(
            last(&two, &MidiChoice::Automatic),
            "Automatic: keying listens to CTR2-MIDI and TinyMIDI, known key adapters."
        );
        assert_eq!(
            last(&ports[..1], &MidiChoice::Automatic),
            "Automatic: no known key adapter, so keying listens to every input."
        );
        assert_eq!(
            describe_ports(&[], &MidiChoice::Automatic),
            [
                "No MIDI inputs. Connect or pair the adapter, then try again.",
                "Automatic: keying will listen when an input is connected.",
            ]
        );
        assert_eq!(
            describe_ports(&[port("name:Paddle", "Paddle")], &MidiChoice::Automatic)[1],
            "Paddle. Id: none from the system"
        );
    }

    #[test]
    fn same_named_inputs_are_numbered() {
        let ports = [port("B", "CTR2-MIDI"), port("A", "CTR2-MIDI")];
        let lines = describe_ports(&ports, &MidiChoice::Automatic);
        assert_eq!(lines[1], "CTR2-MIDI, 1 of 2, a known key adapter. Id: A");
        assert_eq!(lines[2], "CTR2-MIDI, 2 of 2, a known key adapter. Id: B");
    }

    #[test]
    fn statuses_are_printed_in_words() {
        use textweaver_app::cw_midi::OpenFailure;
        let p = port("IDENTITY-1", "CTR2-MIDI");
        let role = MidiRole::Any;
        let listening = MidiStatus::Listening {
            port: p.clone(),
            role,
        };
        assert_eq!(
            describe_status(&listening, None, &[]),
            "MIDI: listening to CTR2-MIDI. Id: IDENTITY-1"
        );
        assert_eq!(
            describe_status(&listening, None, &[(p.clone(), MidiRole::Chosen)]),
            "MIDI: listening to CTR2-MIDI, chosen by your settings. Id: IDENTITY-1"
        );
        assert_eq!(
            describe_status(&listening, None, &[(p.clone(), MidiRole::Known)]),
            "MIDI: listening to CTR2-MIDI, a known key adapter. Id: IDENTITY-1"
        );
        let why = |kind, text: &str| OpenFailure {
            kind,
            text: text.into(),
        };
        let all = [
            MidiStatus::Slow {
                port: p.clone(),
                role,
            },
            MidiStatus::Retrying {
                port: p.clone(),
                role,
                why: why(FailureKind::WillNotOpen, "invalid port"),
            },
            MidiStatus::GaveUp {
                port: p.clone(),
                role,
                why: why(FailureKind::NoAnswer, ""),
            },
            MidiStatus::GaveUp {
                port: p.clone(),
                role,
                why: why(FailureKind::WillNotOpen, "invalid port"),
            },
            MidiStatus::GaveUp {
                port: p.clone(),
                role,
                why: why(FailureKind::Other, "access denied."),
            },
            MidiStatus::Left {
                port: p.clone(),
                role,
            },
            MidiStatus::NoInputs,
            MidiStatus::ListFailed(ListFailure::Error("no MIDI service".into())),
            MidiStatus::ListFailed(ListFailure::NoAnswer),
            MidiStatus::ListGaveUp(ListFailure::Error("no MIDI service".into())),
            MidiStatus::ListGaveUp(ListFailure::NoAnswer),
            MidiStatus::Waiting { name: "X".into() },
            MidiStatus::Ambiguous {
                name: "X".into(),
                count: 2,
            },
            MidiStatus::Narrowed { closed: 1 },
        ];
        for s in &all {
            let line = describe_status(s, None, &[]);
            assert!(line.starts_with("MIDI: "), "{line}");
            assert!(!line.contains(".."), "{line}");
        }
        assert_eq!(
            describe_status(&all[4], None, &[]),
            "MIDI: cannot open CTR2-MIDI, after 60 seconds. The system says: access denied."
        );
        assert_eq!(
            describe_status(&MidiStatus::NoInputs, Some("ctr2"), &[]),
            "MIDI: no inputs named like ctr2. The monitor listens when one is connected; tw cw ports lists them."
        );
    }

    #[test]
    fn keys_are_said_in_words() {
        let k = KeyEvent::new_with_kind(
            KeyCode::Char('['),
            KeyModifiers::NONE,
            KeyEventKind::Release,
        );
        assert_eq!(describe_key(&k), "Key [ (character 005B) up");
        let k = KeyEvent::new_with_kind(
            KeyCode::Modifier(ModifierKeyCode::RightControl),
            KeyModifiers::CONTROL,
            KeyEventKind::Press,
        );
        assert_eq!(
            describe_key(&k),
            "Key Right Control down, with Control held"
        );
    }

    #[test]
    fn the_key_action_is_said_and_tapped_presses_marked() {
        let mut s = Settings::default();
        assert_eq!(
            key_action_line(&s),
            "Key action: dit key hold, dah key hold."
        );
        s.speech.cw.keys_preset = CwKeys::Brackets;
        s.speech.cw.keys_dah_action = CwKeyAction::Tap;
        assert_eq!(
            key_action_line(&s),
            "Key action: dit key hold, dah key tap."
        );
        let taps = textweaver_app::cw_tap::tap_key_names(&s);
        assert_eq!(taps, [KeyName::BRACKET_RIGHT]);
        let press =
            |c: char, kind| KeyEvent::new_with_kind(KeyCode::Char(c), KeyModifiers::NONE, kind);
        assert_eq!(
            describe_key_with(&press(']', KeyEventKind::Press), &taps),
            "Key ] (character 005D) down, tap"
        );
        assert_eq!(
            describe_key_with(&press(']', KeyEventKind::Release), &taps),
            "Key ] (character 005D) up"
        );
        assert_eq!(
            describe_key_with(&press('[', KeyEventKind::Press), &taps),
            "Key [ (character 005B) down"
        );
        s.speech.cw.keys_preset = CwKeys::Off;
        assert_eq!(
            key_action_line(&s),
            "Key action: no keyboard keys key Morse code in your settings."
        );
    }
}

//! The speech-dispatcher backend against a fake SSIP server (every OS, over
//! TCP) and, when `TEXTWEAVER_SPEECHD=1`, against a real speech-dispatcher
//! with its espeak-ng module started by the test on a private socket with
//! ALSA's null device (the dev container; nothing is played aloud).
#![cfg(feature = "speechd")]

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use textweaver_speech::backends::speechd::{SpeechdAddress, SpeechdBackend};
use textweaver_speech::core::{CharPos, CharRange, Rate, Utterance, UtteranceId};
use textweaver_speech::{
    EventSink, NormalizeConfig, RawEvent, ServiceConfig, SpeechBackend, SpeechService,
    SpeechStatus, VoiceParams,
};

/// A fake speech-dispatcher: answers every command, and for each message
/// either plays it at once (BEGIN, every mark, END) or holds it until
/// CANCEL (then CANCELED, followed by a late END that must be ignored).
struct FakeServer {
    port: u16,
    lines: Arc<Mutex<Vec<String>>>,
    thread: Option<JoinHandle<()>>,
}

impl FakeServer {
    fn start(hold: bool) -> Self {
        Self::start_gated(hold, None)
    }

    /// With a `gate`, the server answers `CANCEL SELF` only once the gate
    /// opens (a slow server).
    fn start_gated(hold: bool, gate: Option<Receiver<()>>) -> Self {
        Self::start_with(hold, gate, false)
    }

    /// With `slow_all`, the gate holds every answer after the voice list
    /// (a server busy with something else).
    fn start_with(hold: bool, gate: Option<Receiver<()>>, slow_all: bool) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let lines = Arc::new(Mutex::new(Vec::new()));
        let log = Arc::clone(&lines);
        let thread = std::thread::spawn(move || {
            let Ok((stream, _)) = listener.accept() else {
                return;
            };
            serve(stream, &log, hold, gate.as_ref(), slow_all);
        });
        FakeServer {
            port,
            lines,
            thread: Some(thread),
        }
    }

    fn address(&self) -> SpeechdAddress {
        SpeechdAddress::Inet {
            host: "127.0.0.1".into(),
            port: self.port,
        }
    }

    /// Every line the server read, asked for once the backend is dropped.
    /// The backend's last line, QUIT, is read on the server's thread, so
    /// this waits for that thread to end first (five seconds at most). It
    /// read the list at once before, and on a slow machine QUIT was not
    /// yet in it.
    fn lines(&self) -> Vec<String> {
        let t0 = Instant::now();
        while self.thread.as_ref().is_some_and(|t| !t.is_finished())
            && t0.elapsed() < Duration::from_secs(5)
        {
            std::thread::sleep(Duration::from_millis(5));
        }
        self.lines.lock().unwrap().clone()
    }
}

impl Drop for FakeServer {
    fn drop(&mut self) {
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn serve(
    stream: TcpStream,
    log: &Mutex<Vec<String>>,
    hold: bool,
    gate: Option<&Receiver<()>>,
    slow_all: bool,
) {
    let mut out = stream.try_clone().unwrap();
    let mut listed = false;
    let mut reader = BufReader::new(stream);
    let mut next_msg = 1u64;
    let mut held: Vec<u64> = Vec::new();
    let mut send = |s: &str| {
        let _ = out.write_all(s.replace('\n', "\r\n").as_bytes());
    };
    let mut line = String::new();
    loop {
        line.clear();
        if reader.read_line(&mut line).unwrap_or(0) == 0 {
            return;
        }
        let cmd = line.trim_end().to_owned();
        log.lock().unwrap().push(cmd.clone());
        if slow_all
            && listed
            && let Some(g) = gate
        {
            // Busy: the first answer after the voice list waits.
            let _ = g.recv();
            listed = false;
        }
        if cmd == "LIST SYNTHESIS_VOICES" {
            listed = true;
        }
        match cmd.as_str() {
            "LIST SYNTHESIS_VOICES" => send(
                "249-English (America)\ten-US\tnone\n249-German+Adam\tde\tAdam\n249 OK VOICE LIST SENT\n",
            ),
            "SPEAK" => {
                send("230 OK RECEIVING DATA\n");
                let mut data = String::new();
                loop {
                    line.clear();
                    if reader.read_line(&mut line).unwrap_or(0) == 0 {
                        return;
                    }
                    let l = line.trim_end().to_owned();
                    if l == "." {
                        break;
                    }
                    log.lock().unwrap().push(l.clone());
                    data.push_str(&l);
                }
                let id = next_msg;
                next_msg += 1;
                send(&format!("225-{id}\n225 OK MESSAGE QUEUED\n"));
                let marks = data.matches("<mark name=\"").count();
                if hold {
                    send(&format!("701-{id}\n701-1\n701 BEGIN\n"));
                    held.push(id);
                } else {
                    send(&format!("701-{id}\n701-1\n701 BEGIN\n"));
                    for m in 0..marks {
                        send(&format!("700-{id}\n700-1\n700-{m}\n700 INDEX MARK\n"));
                    }
                    send(&format!("702-{id}\n702-1\n702 END\n"));
                }
            }
            "CANCEL SELF" => {
                if let Some(g) = gate.filter(|_| !slow_all) {
                    let _ = g.recv();
                }
                send("213 OK CANCELED\n");
                for id in held.drain(..) {
                    send(&format!("703-{id}\n703-1\n703 CANCELED\n"));
                    // A late notification for a cancelled message.
                    send(&format!("702-{id}\n702-1\n702 END\n"));
                }
            }
            "PAUSE SELF" => send("211 OK PAUSED\n"),
            "RESUME SELF" => send("212 OK RESUMED\n"),
            "QUIT" => {
                send("231 HAPPY HACKING\n");
                return;
            }
            c if c.starts_with("SET SELF SYNTHESIS_VOICE Refused") => {
                send("409 ERR NO SUCH VOICE\n");
            }
            c if c.starts_with("SET ") => send("200 OK SET\n"),
            _ => send("300 ERR UNKNOWN COMMAND\n"),
        }
    }
}

#[derive(Default)]
struct Collect(Vec<(UtteranceId, RawEvent)>);

impl EventSink for Collect {
    fn emit(&mut self, id: UtteranceId, event: RawEvent) {
        self.0.push((id, event));
    }
    fn is_current(&self, _: UtteranceId) -> bool {
        true
    }
}

fn poll_until(b: &mut SpeechdBackend, sink: &mut Collect, done: impl Fn(&Collect) -> bool) {
    for _ in 0..500 {
        b.poll(sink);
        if done(sink) {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("timed out; events so far: {:?}", sink.0);
}

#[test]
fn backend_speaks_with_a_mark_before_every_word() {
    let server = FakeServer::start(false);
    let mut b = SpeechdBackend::connect(&server.address()).unwrap();
    let voices = b.voices().unwrap();
    assert_eq!(voices.len(), 2);
    assert_eq!(voices[1].id, "German+Adam");
    assert_eq!(voices[1].languages, ["de"]);
    assert_eq!(voices[1].tags, ["Adam"]);
    b.set_params(&VoiceParams {
        voice: Some("German+Adam".into()),
        rate: Rate::Wpm(265),
        ..VoiceParams::default()
    })
    .unwrap();
    assert_eq!(b.effective_wpm(), 264);
    let mut u = Utterance::literal("Hello, brave world.", CharPos(0));
    u.id = UtteranceId {
        generation: 1,
        chunk: 0,
    };
    let mut sink = Collect::default();
    b.speak(&u, &mut sink).unwrap();
    poll_until(&mut b, &mut sink, |s| {
        s.0.last().is_some_and(|(_, e)| *e == RawEvent::Finished)
    });
    let events: Vec<RawEvent> = sink.0.iter().map(|(_, e)| e.clone()).collect();
    let word = |a, b| RawEvent::Word {
        byte_range: a..b,
        audio_ms: None,
    };
    assert_eq!(
        events,
        [
            RawEvent::Started,
            word(0, 5),
            word(7, 12),
            word(13, 18),
            RawEvent::Finished
        ]
    );
    drop(b);
    let lines = server.lines();
    let expect = [
        "SET SELF CLIENT_NAME user:textweaver:main",
        "SET SELF SSML_MODE on",
        "SET SELF NOTIFICATION ALL on",
        "LIST SYNTHESIS_VOICES",
        "SET SELF LANGUAGE de",
        "SET SELF SYNTHESIS_VOICE German+Adam",
        "SET SELF RATE 34",
        "SET SELF PITCH 0",
        "SET SELF VOLUME 100",
        "SPEAK",
        "<speak><mark name=\"0\"/>Hello, <mark name=\"1\"/>brave <mark name=\"2\"/>world.</speak>",
        "QUIT",
    ];
    assert_eq!(lines, expect);
}

#[test]
fn stop_cancels_and_late_events_are_ignored() {
    let server = FakeServer::start(true);
    let mut b = SpeechdBackend::connect(&server.address()).unwrap();
    let mut sink = Collect::default();
    let u = Utterance::literal("One two.", CharPos(0));
    b.speak(&u, &mut sink).unwrap();
    poll_until(&mut b, &mut sink, |s| !s.0.is_empty());
    b.pause().unwrap();
    b.resume().unwrap();
    b.stop();
    // The server sends the late notifications right after its answer to
    // CANCEL; the answer to one more command comes after them on the same
    // connection, so once it is in, so are they. (Before: a 100 ms sleep.)
    b.load_voices().unwrap();
    b.poll(&mut sink);
    assert_eq!(sink.0.len(), 1, "only Started: {:?}", sink.0);
    drop(b);
    let lines = server.lines();
    assert!(lines.ends_with(&[
        "PAUSE SELF".to_owned(),
        "RESUME SELF".to_owned(),
        "CANCEL SELF".to_owned(),
        "LIST SYNTHESIS_VOICES".to_owned(),
        "QUIT".to_owned()
    ]));
}

#[test]
fn stop_does_not_wait_for_the_server() {
    // Before: Stop waited for the server's answer (up to five seconds
    // when the server was busy), and so did everything queued behind it
    // on the speech thread.
    let (release, gate) = mpsc::channel();
    let server = FakeServer::start_gated(true, Some(gate));
    let mut b = SpeechdBackend::connect(&server.address()).unwrap();
    // Dropped before the backend and the server, so a failing assertion
    // cannot leave the server waiting on the gate while the backend waits
    // for the server to hang up.
    let release = release;
    let mut sink = Collect::default();
    let mut u = Utterance::literal("One two.", CharPos(0));
    u.id = UtteranceId {
        generation: 1,
        chunk: 0,
    };
    b.speak(&u, &mut sink).unwrap();
    poll_until(&mut b, &mut sink, |s| !s.0.is_empty());
    let t0 = Instant::now();
    b.stop();
    // The server has not answered yet (it waits for `release`); a Stop
    // that waited would take the whole five-second reply timeout.
    assert!(t0.elapsed() < Duration::from_secs(4), "{:?}", t0.elapsed());
    release.send(()).unwrap();
    // The next command gets its own answer, not the one to CANCEL.
    let voices = b.load_voices().unwrap();
    assert_eq!(voices.len(), 2);
    b.poll(&mut sink);
    assert_eq!(sink.0.len(), 1, "only Started: {:?}", sink.0);
    drop(b);
    assert!(server.lines().ends_with(&[
        "CANCEL SELF".to_owned(),
        "LIST SYNTHESIS_VOICES".to_owned(),
        "QUIT".to_owned()
    ]));
}

#[test]
fn a_voice_the_server_did_not_list_is_refused_at_once() {
    let server = FakeServer::start(false);
    let mut b = SpeechdBackend::connect(&server.address()).unwrap();
    // Checked against the list read when connecting: no round trip.
    let err = b
        .set_params(&VoiceParams {
            voice: Some("Refused Voice".into()),
            ..VoiceParams::default()
        })
        .unwrap_err();
    assert_eq!(
        err,
        textweaver_speech::SpeechError::UnknownVoice("Refused Voice".into())
    );
    // The session goes on: the next command gets its own reply.
    b.pause().unwrap();
    drop(b);
    drop(server);
    // Nothing listening (port 1 is reserved and unused): a clear error,
    // not a hang.
    let closed = SpeechdAddress::Inet {
        host: "127.0.0.1".into(),
        port: 1,
    };
    let e = SpeechdBackend::connect(&closed).unwrap_err();
    assert!(e.to_string().contains("speech-dispatcher"), "{e}");
}

#[test]
fn nothing_waits_for_the_server_after_connecting() {
    // Before: every setting, SPEAK, PAUSE, and RESUME waited for its answer
    // (up to five seconds each) on the speech thread.
    let (release, gate) = mpsc::channel();
    let server = FakeServer::start_with(false, Some(gate), true);
    let mut b = SpeechdBackend::connect(&server.address()).unwrap();
    let release = release;
    let mut sink = Collect::default();
    let mut u = Utterance::literal("Busy server here.", CharPos(0));
    u.id = UtteranceId {
        generation: 1,
        chunk: 0,
    };
    let t0 = Instant::now();
    b.set_params(&VoiceParams {
        rate: Rate::Wpm(200),
        ..VoiceParams::default()
    })
    .unwrap();
    b.speak(&u, &mut sink).unwrap();
    b.pause().unwrap();
    b.resume().unwrap();
    b.poll(&mut sink);
    // The server has answered nothing yet (it waits for `release`).
    assert!(t0.elapsed() < Duration::from_secs(1), "{:?}", t0.elapsed());
    assert!(sink.0.is_empty());
    release.send(()).unwrap();
    poll_until(&mut b, &mut sink, |s| {
        s.0.last().is_some_and(|(_, e)| *e == RawEvent::Finished)
    });
    let words = sink
        .0
        .iter()
        .filter(|(_, e)| matches!(e, RawEvent::Word { .. }))
        .count();
    assert_eq!(words, 3);
}

fn service(addr: SpeechdAddress) -> SpeechService {
    SpeechService::spawn(
        Box::new(move || {
            SpeechdBackend::connect(&addr).map(|b| Box::new(b) as Box<dyn SpeechBackend>)
        }),
        ServiceConfig {
            normalize: NormalizeConfig::none(),
            ..ServiceConfig::default()
        },
    )
    .unwrap()
}

fn read_positions(s: &SpeechService, utterances: Vec<Utterance>) -> Vec<CharRange> {
    let g = s.read(utterances);
    let mut words = Vec::new();
    loop {
        match s.statuses().recv_timeout(Duration::from_secs(20)) {
            Ok(SpeechStatus::Position {
                generation,
                source_range: Some(r),
                ..
            }) if generation == g => words.push(r),
            Ok(SpeechStatus::Finished { generation }) if generation == g => break,
            Ok(SpeechStatus::BackendError(e)) => panic!("{e}"),
            Ok(_) => {}
            Err(e) => panic!("no Finished: {e}; words {words:?}"),
        }
    }
    words
}

#[test]
fn the_service_reads_with_word_positions() {
    let server = FakeServer::start(false);
    let s = service(server.address());
    let words = read_positions(
        &s,
        vec![
            Utterance::literal("One two.", CharPos(0)),
            Utterance::literal("Three.", CharPos(9)),
        ],
    );
    assert_eq!(
        words,
        [
            CharRange::new(0, 3),
            CharRange::new(4, 7),
            CharRange::new(9, 14)
        ]
    );
    s.shutdown();
}

/// A real speech-dispatcher with its espeak-ng module, on a private socket
/// with ALSA's null device, so nothing is heard.
#[test]
#[ignore = "needs speech-dispatcher with sd_espeak-ng; run with TEXTWEAVER_SPEECHD=1"]
fn real_speech_dispatcher_reports_every_word() {
    if std::env::var("TEXTWEAVER_SPEECHD").as_deref() != Ok("1") {
        eprintln!("TEXTWEAVER_SPEECHD is not 1; skipping");
        return;
    }
    let Some(server) = RealServer::start() else {
        return;
    };
    let s = service(SpeechdAddress::Unix(server.socket.clone()));
    let words = read_positions(
        &s,
        vec![Utterance::literal("Hello brave new world.", CharPos(0))],
    );
    assert_eq!(
        words,
        [
            CharRange::new(0, 5),
            CharRange::new(6, 11),
            CharRange::new(12, 15),
            CharRange::new(16, 21)
        ]
    );
    // Stop right after starting a longer reading. ALSA's null device does
    // not pace audio, so the reading may already be over; either way,
    // nothing about it may follow `Stopped`.
    let g = s.read(vec![Utterance::literal(
        "one two three four five six seven eight nine ten eleven twelve.",
        CharPos(0),
    )]);
    s.stop();
    let mut after_stop = Vec::new();
    let mut stopped = false;
    while let Ok(st) = s.statuses().recv_timeout(Duration::from_secs(2)) {
        if st == (SpeechStatus::Stopped { generation: g }) {
            stopped = true;
        } else if stopped && st.generation() == Some(g) {
            after_stop.push(st);
        }
    }
    assert!(stopped);
    assert!(after_stop.is_empty(), "{after_stop:?}");
    s.shutdown();
    eprintln!(
        "real speech-dispatcher: {} words reported in order",
        words.len()
    );
}

/// Where `spd-say` finds speech-dispatcher when there is no
/// `XDG_RUNTIME_DIR` (a container, a session without logind): the socket in
/// `~/.cache`, spawning the server there if it is not running. The backend
/// counted as not available there while `spd-say` worked. Run in the dev
/// container with `TEXTWEAVER_SPEECHD=1`, `speech-dispatcher-espeak-ng`,
/// and a user configuration that sends audio to ALSA's null device (see
/// the Agent D4 notes in the agent briefs).
#[test]
#[ignore = "needs speech-dispatcher with sd_espeak-ng and no XDG_RUNTIME_DIR; run with TEXTWEAVER_SPEECHD=1"]
fn the_server_is_found_or_spawned_without_a_runtime_dir() {
    if std::env::var("TEXTWEAVER_SPEECHD").as_deref() != Ok("1")
        || std::env::var_os("XDG_RUNTIME_DIR").is_some()
    {
        eprintln!("TEXTWEAVER_SPEECHD is not 1, or XDG_RUNTIME_DIR is set; skipping");
        return;
    }
    assert!(
        textweaver_speech::backends::speechd::available(),
        "speech-dispatcher counted as not available"
    );
    let b = SpeechdBackend::connect_default().expect("connected, spawning the server");
    assert!(!b.voices().unwrap().is_empty(), "no voices");
    let home = std::path::PathBuf::from(std::env::var_os("HOME").unwrap());
    let socket = std::env::var_os("XDG_CACHE_HOME")
        .map_or_else(|| home.join(".cache"), std::path::PathBuf::from)
        .join("speech-dispatcher/speechd.sock");
    assert!(socket.exists(), "{}", socket.display());
    drop(b);
    // Connecting again reaches the running server.
    assert!(SpeechdBackend::connect_default().is_ok());
}

struct RealServer {
    socket: std::path::PathBuf,
    child: std::process::Child,
    _dir: tempfile::TempDir,
}

impl RealServer {
    fn start() -> Option<Self> {
        let module = std::path::Path::new("/usr/lib/speech-dispatcher-modules/sd_espeak-ng");
        if !module.exists() {
            eprintln!(
                "speech-dispatcher's espeak-ng module is not installed \
                 (apt-get install speech-dispatcher-espeak-ng); skipping"
            );
            return None;
        }
        let dir = tempfile::tempdir().unwrap();
        let conf = dir.path().join("conf");
        let status = std::process::Command::new("cp")
            .arg("-r")
            .arg("/etc/speech-dispatcher")
            .arg(&conf)
            .status()
            .unwrap();
        assert!(status.success());
        let mut f = std::fs::OpenOptions::new()
            .append(true)
            .open(conf.join("speechd.conf"))
            .unwrap();
        writeln!(
            f,
            "AudioOutputMethod \"alsa\"\nAudioALSADevice \"null\"\n\
             AddModule \"espeak-ng\" \"sd_espeak-ng\" \"espeak-ng.conf\"\n\
             DefaultModule espeak-ng"
        )
        .unwrap();
        let socket = dir.path().join("speechd.sock");
        let child = std::process::Command::new("speech-dispatcher")
            .args(["-s", "-t", "30", "-c", "unix_socket", "-S"])
            .arg(&socket)
            .arg("-C")
            .arg(&conf)
            .arg("-L")
            .arg(dir.path())
            .spawn()
            .unwrap();
        for _ in 0..100 {
            if socket.exists() {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(socket.exists(), "speech-dispatcher did not start");
        Some(RealServer {
            socket,
            child,
            _dir: dir,
        })
    }
}

impl Drop for RealServer {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

//! Tests of crate::cw_midi. No test opens a device, plays a sound or
//! waits on real time: the watch is given its times, and the threads run
//! over a [`StandIn`], which is also the clock.

use super::*;

fn port(id: &str, name: &str) -> MidiPort {
    MidiPort {
        id: id.into(),
        name: name.into(),
    }
}

fn ctr2() -> MidiPort {
    port("ID-CTR2", "CTR2-MIDI")
}
fn volt() -> MidiPort {
    port("ID-VOLT", "Volt 4")
}
fn seaboard() -> MidiPort {
    port("ID-SEA", "Seaboard Block M MCQ8 (Bluetooth MIDI IN)")
}

fn chosen(id: &str, name: &str) -> MidiChoice {
    MidiChoice::Chosen {
        id: id.into(),
        name: name.into(),
    }
}

fn secs(s: u64) -> Duration {
    Duration::from_secs(s)
}

fn opens(steps: &[Step]) -> Vec<String> {
    steps
        .iter()
        .filter_map(|s| match s {
            Step::Open(p, _) => Some(p.id.clone()),
            _ => None,
        })
        .collect()
}

fn said(steps: &[Step]) -> Vec<MidiStatus> {
    steps
        .iter()
        .filter_map(|s| match s {
            Step::Say(m) => Some(m.clone()),
            _ => None,
        })
        .collect()
}

fn failure(kind: FailureKind, text: &str) -> OpenFailure {
    OpenFailure {
        kind,
        text: text.into(),
    }
}

// The choice, and what it finds.

#[test]
fn identity_wins_over_name() {
    // The saved identity belongs to the renamed device; another device
    // now has the saved name.
    let ports = [port("A", "Old name"), port("B", "CTR2-MIDI")];
    let r = resolve(&chosen("A", "CTR2-MIDI"), &ports, false);
    assert_eq!(r.open, vec![(port("A", "Old name"), MidiRole::Chosen)]);
    assert_eq!(r.note, None);
}

#[test]
fn a_changed_identity_is_found_by_name() {
    let ports = [port("NEW", "CTR2-MIDI"), volt()];
    let r = resolve(&chosen("OLD", "ctr2-midi "), &ports, false);
    assert_eq!(
        r.open,
        vec![(port("NEW", "CTR2-MIDI"), MidiRole::ChosenByName)]
    );
}

#[test]
fn a_renamed_port_is_found_by_identity() {
    let ports = [port("ID-CTR2", "My paddle"), volt()];
    let r = resolve(&chosen("ID-CTR2", "CTR2-MIDI"), &ports, false);
    assert_eq!(
        r.open,
        vec![(port("ID-CTR2", "My paddle"), MidiRole::Chosen)]
    );
}

#[test]
fn typed_text_finds_one_input_by_name() {
    let ports = [ctr2(), volt()];
    let r = resolve(&chosen("ctr2", ""), &ports, false);
    assert_eq!(r.open, vec![(ctr2(), MidiRole::ChosenByName)]);
    let r = resolve(&chosen("o", ""), &[volt(), seaboard()], false);
    assert_eq!(r.note, Some(Unresolved::Ambiguous(2)));
    let r = resolve(&chosen("nothing", ""), &ports, false);
    assert_eq!(r.note, Some(Unresolved::NotConnected));
}

#[test]
fn two_inputs_with_the_chosen_name_open_neither() {
    let ports = [port("X1", "CTR2-MIDI"), port("X2", "CTR2-MIDI")];
    let r = resolve(&chosen("GONE", "CTR2-MIDI"), &ports, false);
    assert!(r.open.is_empty());
    assert_eq!(r.note, Some(Unresolved::Ambiguous(2)));
    let mut w = Watch::new(chosen("GONE", "CTR2-MIDI"));
    let steps = w.listed(secs(0), Ok(ports.to_vec()));
    assert!(opens(&steps).is_empty());
    assert_eq!(
        said(&steps),
        vec![MidiStatus::Ambiguous {
            name: "CTR2-MIDI".into(),
            count: 2
        }]
    );
}

#[test]
fn the_watch_keeps_the_identity_it_found() {
    let mut w = Watch::new(chosen("OLD", "CTR2-MIDI"));
    let found = port("NEW", "CTR2-MIDI");
    let steps = w.listed(secs(0), Ok(vec![found.clone()]));
    assert_eq!(opens(&steps), vec!["NEW"]);
    w.opened("NEW");
    // It leaves, is renamed, and returns.
    let steps = w.listed(secs(2), Ok(vec![]));
    assert!(steps.contains(&Step::Close("NEW".into())));
    let renamed = port("NEW", "Paddle");
    let steps = w.listed(secs(4), Ok(vec![renamed.clone()]));
    assert_eq!(steps.first(), Some(&Step::Open(renamed, MidiRole::Chosen)));
}

#[test]
fn inputs_with_no_identity_are_chosen_together() {
    assert_eq!(saved_id("name#2:X"), "name:X");
    assert_eq!(saved_id("name:X"), "name:X");
    assert_eq!(saved_id("USB#2:X"), "USB#2:X");
    let made = assign_ids(vec![
        (String::new(), "X".into()),
        ("dup".into(), "X".into()),
        ("dup".into(), "Y".into()),
        ("real".into(), "Z".into()),
    ]);
    let ids: Vec<&str> = made.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, ["name#1:X", "name#2:X", "name:Y", "real"]);
    for order in [
        vec![port("name#1:X", "X"), port("name#2:X", "X")],
        vec![port("name#2:X", "X"), port("name#1:X", "X")],
    ] {
        let r = resolve(&chosen("name:X", "X"), &order, false);
        assert_eq!(r.open.len(), 2);
        assert!(r.open.iter().all(|(_, role)| *role == MidiRole::Chosen));
    }
    // Twins found by name are one input, not two that clash.
    let r = resolve(
        &chosen("GONE", "X"),
        &[port("name#1:X", "X"), port("name#2:X", "X")],
        false,
    );
    assert_eq!(r.open.len(), 2);
}

#[test]
fn the_port_option_takes_an_identity_or_a_name() {
    let ports = [ctr2(), volt(), port("ID-2", "CTR2-MIDI")];
    let r = resolve(&MidiChoice::Matching("ID-VOLT".into()), &ports, false);
    assert_eq!(r.open, vec![(volt(), MidiRole::Any)]);
    let r = resolve(&MidiChoice::Matching("ctr2".into()), &ports, false);
    assert_eq!(r.open.len(), 2);
    let r = resolve(&MidiChoice::Matching("nothing".into()), &ports, false);
    assert_eq!(r.note, Some(Unresolved::NoInputs));
}

#[test]
fn only_opens_exactly_the_named_inputs() {
    let ports = [ctr2(), volt(), port("name#1:X", "X"), port("name#2:X", "X")];
    let r = resolve(&MidiChoice::Only(vec!["ID-VOLT".into()]), &ports, false);
    assert_eq!(r.open, vec![(volt(), MidiRole::Any)]);
    assert_eq!(r.note, None);
    // Two inputs of one name with no identity of their own: the saved
    // form names neither for sure, so neither is opened.
    let r = resolve(&MidiChoice::Only(vec!["name:X".into()]), &ports, true);
    assert!(r.open.is_empty(), "{:?}", r.open);
    // One twin named by its full identity: not opened, since its place in
    // the listing is all that tells it from the other.
    let r = resolve(&MidiChoice::Only(vec!["name#1:X".into()]), &ports, true);
    assert!(r.open.is_empty(), "{:?}", r.open);
    // Both twins named: both opened.
    let both = vec!["name#1:X".into(), "name#2:X".into()];
    let r = resolve(&MidiChoice::Only(both), &ports, true);
    assert_eq!(r.open.len(), 2);
    // A saved form that names one input only is that input.
    let one = [ctr2(), port("name:Y", "Y")];
    let r = resolve(&MidiChoice::Only(vec!["name:Y".into()]), &one, true);
    assert_eq!(r.open.len(), 1);
    // A known adapter that is not named is not opened.
    let r = resolve(&MidiChoice::Only(vec!["ID-GONE".into()]), &ports, false);
    assert!(r.open.is_empty());
    assert_eq!(r.note, Some(Unresolved::NoInputs));
    let r = resolve(&MidiChoice::Only(Vec::new()), &ports, false);
    assert_eq!(r.note, Some(Unresolved::NoInputs));
}

#[test]
fn known_adapter_names() {
    for name in [
        "CTR2-MIDI",
        "Tiny MIDI",
        "TinyMIDI (Bluetooth MIDI IN)",
        "Vail Adapter",
        "HaliKey MIDI",
    ] {
        assert!(is_known_adapter(name), "{name}");
    }
    for name in [
        "Volt 4",
        "Seaboard Block M MCQ8 (Bluetooth MIDI IN)",
        "Available Port",
        "Midi Through",
    ] {
        assert!(!is_known_adapter(name), "{name}");
    }
}

#[test]
fn automatic_opens_only_the_known_adapters() {
    let mut w = Watch::new(MidiChoice::Automatic);
    let steps = w.listed(secs(0), Ok(vec![volt(), ctr2(), seaboard()]));
    assert_eq!(opens(&steps), vec!["ID-CTR2"]);
    let tiny = port("ID-TINY", "TinyMIDI");
    let mut w = Watch::new(MidiChoice::Automatic);
    let steps = w.listed(secs(0), Ok(vec![volt(), ctr2(), tiny]));
    assert_eq!(opens(&steps), vec!["ID-CTR2", "ID-TINY"]);
}

#[test]
fn automatic_with_no_known_adapter_opens_every_input() {
    let mut w = Watch::new(MidiChoice::Automatic);
    let steps = w.listed(secs(0), Ok(vec![volt(), seaboard()]));
    assert_eq!(opens(&steps), vec!["ID-SEA", "ID-VOLT"]);
    assert!(said(&steps).is_empty());
}

#[test]
fn a_known_adapter_arriving_closes_the_others_and_stays() {
    let mut w = Watch::new(MidiChoice::Automatic);
    w.listed(secs(0), Ok(vec![volt(), seaboard()]));
    w.opened("ID-VOLT");
    // The Seaboard's open is still under way.
    let steps = w.listed(secs(2), Ok(vec![volt(), seaboard(), ctr2()]));
    assert!(steps.contains(&Step::Close("ID-VOLT".into())));
    assert!(steps.contains(&Step::Abandon("ID-SEA".into())));
    assert_eq!(said(&steps), vec![MidiStatus::Narrowed { closed: 1 }]);
    assert_eq!(opens(&steps), vec!["ID-CTR2"]);
    w.opened("ID-CTR2");
    // The adapter leaves: nothing else is opened.
    let steps = w.listed(secs(4), Ok(vec![volt(), seaboard()]));
    assert!(opens(&steps).is_empty());
    assert_eq!(
        said(&steps),
        vec![MidiStatus::Left {
            port: ctr2(),
            role: MidiRole::Known
        }]
    );
}

#[test]
fn the_order_of_the_list_changes_nothing() {
    let mut w = Watch::new(MidiChoice::Automatic);
    w.listed(secs(0), Ok(vec![volt(), seaboard()]));
    w.opened("ID-VOLT");
    w.opened("ID-SEA");
    let steps = w.listed(secs(2), Ok(vec![seaboard(), volt()]));
    assert!(steps.is_empty(), "{steps:?}");
}

#[test]
fn a_chosen_input_is_the_only_one_opened() {
    let mut w = Watch::new(chosen("ID-VOLT", "Volt 4"));
    let steps = w.listed(secs(0), Ok(vec![ctr2(), volt(), seaboard()]));
    assert_eq!(opens(&steps), vec!["ID-VOLT"]);
}

#[test]
fn an_input_that_arrives_is_opened() {
    let mut w = Watch::new(MidiChoice::Every);
    let steps = w.listed(secs(0), Ok(vec![]));
    assert_eq!(said(&steps), vec![MidiStatus::NoInputs]);
    let steps = w.listed(secs(2), Ok(vec![volt()]));
    assert_eq!(opens(&steps), vec!["ID-VOLT"]);
    assert_eq!(
        w.opened("ID-VOLT"),
        vec![Step::Say(MidiStatus::Listening {
            port: volt(),
            role: MidiRole::Any
        })]
    );
}

#[test]
fn an_input_that_leaves_is_closed_and_said() {
    let mut w = Watch::new(MidiChoice::Every);
    w.listed(secs(0), Ok(vec![volt(), seaboard()]));
    w.opened("ID-VOLT");
    let steps = w.listed(secs(2), Ok(vec![seaboard()]));
    assert_eq!(
        steps,
        vec![
            Step::Close("ID-VOLT".into()),
            Step::Say(MidiStatus::Left {
                port: volt(),
                role: MidiRole::Any
            })
        ]
    );
    // It comes back: opened again.
    let steps = w.listed(secs(4), Ok(vec![seaboard(), volt()]));
    assert_eq!(opens(&steps), vec!["ID-VOLT"]);
}

#[test]
fn leaving_is_said_once() {
    let mut w = Watch::new(chosen("ID-CTR2", "CTR2-MIDI"));
    w.listed(secs(0), Ok(vec![ctr2()]));
    w.opened("ID-CTR2");
    let steps = w.listed(secs(2), Ok(vec![volt()]));
    assert_eq!(
        steps,
        vec![
            Step::Close("ID-CTR2".into()),
            Step::Say(MidiStatus::Left {
                port: ctr2(),
                role: MidiRole::Chosen
            })
        ]
    );
    assert!(w.listed(secs(4), Ok(vec![volt()])).is_empty());
    // A known adapter leaves an empty list.
    let mut w = Watch::new(MidiChoice::Automatic);
    w.listed(secs(0), Ok(vec![ctr2()]));
    w.opened("ID-CTR2");
    let steps = w.listed(secs(2), Ok(vec![]));
    assert_eq!(
        said(&steps),
        vec![MidiStatus::Left {
            port: ctr2(),
            role: MidiRole::Known
        }]
    );
    assert!(w.listed(secs(4), Ok(vec![])).is_empty());
}

#[test]
fn an_input_still_closing_is_opened_when_freed() {
    let mut w = Watch::new(MidiChoice::Every);
    w.listed(secs(0), Ok(vec![volt()]));
    assert!(w.not_yet("ID-VOLT").is_empty());
    assert_eq!(w.freed("ID-VOLT"), vec![Step::Open(volt(), MidiRole::Any)]);
}

#[test]
fn a_failed_open_is_tried_again_until_the_limit() {
    let mut w = Watch::new(chosen("ID-CTR2", "CTR2-MIDI"));
    w.listed(secs(0), Ok(vec![ctr2()]));
    let why = failure(FailureKind::WillNotOpen, "invalid port");
    let steps = w.open_failed("ID-CTR2", why.clone());
    assert_eq!(
        said(&steps),
        vec![MidiStatus::Retrying {
            port: ctr2(),
            role: MidiRole::Chosen,
            why: why.clone()
        }]
    );
    let mut t = 2;
    while t < 60 {
        let steps = w.listed(secs(t), Ok(vec![ctr2()]));
        assert_eq!(opens(&steps), vec!["ID-CTR2"], "at {t}");
        assert!(said(&steps).is_empty(), "at {t}");
        assert!(w.open_failed("ID-CTR2", why.clone()).is_empty());
        t += 2;
    }
    let steps = w.listed(secs(60), Ok(vec![ctr2()]));
    assert!(opens(&steps).is_empty());
    assert_eq!(
        said(&steps),
        vec![MidiStatus::GaveUp {
            port: ctr2(),
            role: MidiRole::Chosen,
            why
        }]
    );
    assert!(w.listed(secs(62), Ok(vec![ctr2()])).is_empty());
}

#[test]
fn an_open_with_no_answer_is_said_at_4_seconds_and_at_the_limit() {
    let mut w = Watch::new(chosen("ID-SEA", "Seaboard"));
    w.listed(secs(0), Ok(vec![seaboard()]));
    assert!(w.listed(secs(2), Ok(vec![seaboard()])).is_empty());
    let steps = w.listed(secs(4), Ok(vec![seaboard()]));
    assert_eq!(
        steps,
        vec![Step::Say(MidiStatus::Slow {
            port: seaboard(),
            role: MidiRole::Chosen
        })]
    );
    assert!(w.listed(secs(58), Ok(vec![seaboard()])).is_empty());
    let steps = w.listed(secs(60), Ok(vec![seaboard()]));
    assert_eq!(
        steps,
        vec![Step::Say(MidiStatus::GaveUp {
            port: seaboard(),
            role: MidiRole::Chosen,
            why: failure(FailureKind::NoAnswer, "")
        })]
    );
    let status = &said(&steps)[0];
    assert_eq!(status.message_id(), Some("cw-midi-no-answer"));
    assert!(status.is_warning());
}

#[test]
fn a_blocked_open_holds_up_no_other_input() {
    let mut w = Watch::new(MidiChoice::Every);
    w.listed(secs(0), Ok(vec![seaboard()]));
    // The Seaboard gives no answer; the Volt arrives, opens and leaves.
    let steps = w.listed(secs(2), Ok(vec![seaboard(), volt()]));
    assert_eq!(opens(&steps), vec!["ID-VOLT"]);
    assert!(!w.opened("ID-VOLT").is_empty());
    let steps = w.listed(secs(4), Ok(vec![seaboard()]));
    assert!(steps.contains(&Step::Close("ID-VOLT".into())));
}

#[test]
fn a_late_answer_is_taken_when_still_wanted() {
    let mut w = Watch::new(chosen("ID-SEA", "Seaboard"));
    w.listed(secs(0), Ok(vec![seaboard()]));
    w.listed(secs(60), Ok(vec![seaboard()]));
    assert_eq!(
        w.opened("ID-SEA"),
        vec![Step::Say(MidiStatus::Listening {
            port: seaboard(),
            role: MidiRole::Chosen
        })]
    );
}

#[test]
fn gone_is_not_a_failure() {
    let mut w = Watch::new(chosen("ID-CTR2", "CTR2-MIDI"));
    w.listed(secs(0), Ok(vec![ctr2()]));
    assert!(
        w.open_failed("ID-CTR2", failure(FailureKind::Gone, "gone"))
            .is_empty()
    );
    let steps = w.listed(secs(2), Ok(vec![ctr2()]));
    assert_eq!(opens(&steps), vec!["ID-CTR2"]);
    assert!(said(&steps).is_empty());
}

#[test]
fn one_failing_input_among_several_is_not_a_warning() {
    let mut w = Watch::new(MidiChoice::Automatic);
    w.listed(secs(0), Ok(vec![volt(), seaboard()]));
    w.opened("ID-VOLT");
    let why = failure(FailureKind::WillNotOpen, "invalid port");
    let retry = said(&w.open_failed("ID-SEA", why.clone()));
    assert_eq!(retry.len(), 1);
    assert_eq!(retry[0].message_id(), None);
    w.listed(secs(4), Ok(vec![volt(), seaboard()]));
    w.open_failed("ID-SEA", why);
    let steps = w.listed(secs(60), Ok(vec![volt(), seaboard()]));
    let gave_up = said(&steps);
    assert_eq!(gave_up.len(), 1);
    assert_eq!(gave_up[0].message_id(), Some("cw-midi-skipped"));
    assert!(!gave_up[0].is_warning());
    let args = gave_up[0].message_args();
    assert!(!args.iter().any(|(k, _)| *k == "error"));
}

#[test]
fn a_failed_listing_is_said_once_and_ends_at_the_limit() {
    let mut w = Watch::new(MidiChoice::Automatic);
    let err = || Err(ListFailure::Error("no MIDI service.".into()));
    let steps = w.listed(secs(0), err());
    assert_eq!(
        steps,
        vec![Step::Say(MidiStatus::ListFailed(ListFailure::Error(
            "no MIDI service.".into()
        )))]
    );
    for t in (2..60).step_by(2) {
        assert!(w.listed(secs(t), err()).is_empty(), "at {t}");
    }
    let steps = w.listed(secs(60), err());
    assert_eq!(
        steps,
        vec![
            Step::Say(MidiStatus::ListGaveUp(ListFailure::Error(
                "no MIDI service.".into()
            ))),
            Step::StopListing
        ]
    );
    // A listing that answers after that is dropped.
    assert!(w.listed(secs(62), Ok(vec![ctr2()])).is_empty());
    // One good listing between failures starts the count afresh.
    let mut w = Watch::new(MidiChoice::Automatic);
    w.listed(secs(0), err());
    w.listed(secs(30), Ok(vec![]));
    assert_eq!(said(&w.listed(secs(32), err())).len(), 1);
    assert!(w.listed(secs(62), err()).is_empty());
}

#[test]
fn a_listing_with_no_answer_is_said_and_ends_at_the_limit() {
    let mut w = Watch::new(MidiChoice::Automatic);
    let steps = w.listed(secs(0), Err(ListFailure::NoAnswer));
    let status = &said(&steps)[0];
    assert_eq!(status.message_id(), Some("cw-midi-list-no-answer"));
    assert!(w.listed(secs(30), Err(ListFailure::NoAnswer)).is_empty());
    let steps = w.listed(secs(60), Err(ListFailure::NoAnswer));
    assert_eq!(
        said(&steps)[0].message_id(),
        Some("cw-midi-list-gave-up-no-answer")
    );
    assert!(steps.contains(&Step::StopListing));
}

#[test]
fn a_standing_state_is_said_once() {
    let mut w = Watch::new(chosen("ID-CTR2", "CTR2-MIDI"));
    let waiting = MidiStatus::Waiting {
        name: "CTR2-MIDI".into(),
    };
    assert_eq!(
        said(&w.listed(secs(0), Ok(vec![volt()]))),
        vec![waiting.clone()]
    );
    assert!(w.listed(secs(2), Ok(vec![volt()])).is_empty());
    // It ends, and begins again.
    w.listed(secs(4), Ok(vec![ctr2()]));
    w.open_failed("ID-CTR2", failure(FailureKind::Gone, ""));
    assert_eq!(said(&w.listed(secs(6), Ok(vec![]))), vec![waiting]);
}

#[test]
fn every_status_has_its_message_and_values() {
    let p = ctr2();
    let role = MidiRole::Known;
    let names = |s: &MidiStatus| -> Vec<&'static str> {
        s.message_args().iter().map(|(k, _)| *k).collect()
    };
    let cases: Vec<(MidiStatus, &str, Vec<&str>, bool)> = vec![
        (
            MidiStatus::Listening {
                port: p.clone(),
                role,
            },
            "cw-keying-listening",
            vec!["name"],
            false,
        ),
        (
            MidiStatus::Slow {
                port: p.clone(),
                role,
            },
            "cw-midi-slow",
            vec!["name", "seconds"],
            false,
        ),
        (
            MidiStatus::Retrying {
                port: p.clone(),
                role,
                why: failure(FailureKind::Other, "x"),
            },
            "cw-midi-retrying",
            vec!["name", "seconds"],
            false,
        ),
        (
            MidiStatus::GaveUp {
                port: p.clone(),
                role,
                why: failure(FailureKind::Other, "access denied."),
            },
            "cw-keying-midi-failed",
            vec!["name", "error", "seconds"],
            true,
        ),
        (
            MidiStatus::GaveUp {
                port: p.clone(),
                role,
                why: failure(FailureKind::WillNotOpen, "invalid port"),
            },
            "cw-midi-will-not-open",
            vec!["name", "seconds"],
            true,
        ),
        (
            MidiStatus::GaveUp {
                port: p.clone(),
                role,
                why: failure(FailureKind::NoAnswer, ""),
            },
            "cw-midi-no-answer",
            vec!["name", "seconds"],
            true,
        ),
        (
            MidiStatus::GaveUp {
                port: p.clone(),
                role: MidiRole::Any,
                why: failure(FailureKind::Other, "x"),
            },
            "cw-midi-skipped",
            vec!["name", "seconds"],
            false,
        ),
        (
            MidiStatus::Left {
                port: p.clone(),
                role,
            },
            "cw-midi-left",
            vec!["name"],
            false,
        ),
        (
            MidiStatus::Waiting { name: "n".into() },
            "cw-midi-waiting",
            vec!["name"],
            false,
        ),
        (
            MidiStatus::Ambiguous {
                name: "n".into(),
                count: 2,
            },
            "cw-midi-ambiguous",
            vec!["count", "name"],
            true,
        ),
        (MidiStatus::NoInputs, "cw-keying-no-midi", vec![], false),
        (
            MidiStatus::Narrowed { closed: 2 },
            "cw-midi-narrowed",
            vec!["count"],
            false,
        ),
        (
            MidiStatus::ListFailed(ListFailure::Error("e".into())),
            "cw-midi-list-failed",
            vec!["error", "seconds"],
            true,
        ),
        (
            MidiStatus::ListFailed(ListFailure::NoAnswer),
            "cw-midi-list-no-answer",
            vec!["seconds"],
            true,
        ),
        (
            MidiStatus::ListGaveUp(ListFailure::Error("e".into())),
            "cw-midi-list-gave-up",
            vec!["error", "seconds"],
            true,
        ),
        (
            MidiStatus::ListGaveUp(ListFailure::NoAnswer),
            "cw-midi-list-gave-up-no-answer",
            vec!["seconds"],
            true,
        ),
    ];
    for (status, id, args, warning) in cases {
        assert_eq!(status.message_id(), Some(id), "{status:?}");
        assert_eq!(names(&status), args, "{status:?}");
        assert_eq!(status.is_warning(), warning, "{status:?}");
        for (k, v) in status.message_args() {
            if k == "seconds" {
                assert_eq!(v, Arg::Num(60));
            }
            if k == "error" {
                assert!(!matches!(&v, Arg::Str(s) if s.ends_with('.')));
            }
        }
    }
    let any_slow = MidiStatus::Slow {
        port: p,
        role: MidiRole::Any,
    };
    assert_eq!(any_slow.message_id(), None);
}

// The clock of stamps.

#[test]
fn the_first_message_is_timed_at_its_arrival() {
    let t0 = Instant::now();
    let mut c = StampClock::default();
    assert_eq!(c.at(5_000_000, t0), t0);
}

#[test]
fn the_time_between_contacts_follows_the_stamps() {
    let t0 = Instant::now();
    let mut c = StampClock::default();
    c.at(1_000_000, t0);
    // Stamped 60 ms later, arriving 70 ms later: the stamp's 60 ms.
    let at = c.at(1_060_000, t0 + Duration::from_millis(70));
    assert_eq!(at, t0 + Duration::from_millis(60));
}

#[test]
fn a_stamp_never_puts_a_contact_in_the_future() {
    let t0 = Instant::now();
    let mut c = StampClock::default();
    c.at(0, t0);
    let arrived = t0 + Duration::from_millis(10);
    assert_eq!(c.at(50_000, arrived), arrived);
}

#[test]
fn a_stamp_never_moves_a_contact_back_more_than_15_ms() {
    let t0 = Instant::now();
    let mut c = StampClock::default();
    c.at(0, t0);
    let arrived = t0 + Duration::from_millis(100);
    // The stamp says 80 ms: 20 ms back, too far; arrival is used.
    assert_eq!(c.at(80_000, arrived), arrived);
    // From the new anchor, 15 ms back is allowed.
    let later = arrived + Duration::from_millis(115);
    assert_eq!(
        c.at(80_000 + 100_000, later),
        later - Duration::from_millis(15)
    );
}

#[test]
fn contacts_never_go_out_of_order() {
    let t0 = Instant::now();
    let mut c = StampClock::default();
    c.at(0, t0);
    let a = c.at(10_000, t0 + Duration::from_millis(12));
    // A stamp below the anchor's: arrival, but never before `a`.
    let b = c.at(5_000, t0 + Duration::from_millis(9));
    assert!(b >= a);
}

#[test]
fn stamps_that_stand_still_or_go_back_give_arrival_times() {
    let t0 = Instant::now();
    let mut c = StampClock::default();
    c.at(7, t0);
    for ms in [30u64, 60, 90] {
        let arrived = t0 + Duration::from_millis(ms);
        assert_eq!(c.at(7, arrived), arrived);
    }
    let arrived = t0 + Duration::from_millis(120);
    assert_eq!(c.at(3, arrived), arrived);
}

// The threads, over a stand-in.

/// What a listener heard: statuses and messages, each with the
/// listener's tag.
#[derive(Clone, Default)]
struct Heard(Arc<Mutex<Vec<String>>>);

impl Heard {
    fn all(&self) -> Vec<String> {
        lock(&self.0).clone()
    }
    fn listen(
        &self,
        inputs: &Arc<MidiInputs>,
        choice: MidiChoice,
        tag: &'static str,
    ) -> MidiListener {
        let (a, b) = (self.clone(), self.clone());
        inputs
            .listen(
                choice,
                move |e: &MidiEvent<'_>| {
                    lock(&a.0).push(format!("{tag} message {} {:?}", e.port.id, e.bytes));
                },
                move |s: MidiStatus| lock(&b.0).push(format!("{tag} {s:?}")),
            )
            .expect("listen")
    }
}

fn stand_in(ports: Vec<MidiPort>) -> (StandIn, Arc<MidiInputs>) {
    let s = StandIn::new();
    s.set_ports(ports);
    let inputs = MidiInputs::by_hand(s.clone());
    (s, inputs)
}

fn opens_in(log: &[String]) -> usize {
    log.iter().filter(|l| l.starts_with("open ")).count()
}

#[test]
fn opens_by_identity_when_the_order_changes() {
    let (s, inputs) = stand_in(vec![volt(), seaboard()]);
    s.block_listing();
    let heard = Heard::default();
    let _l = heard.listen(&inputs, MidiChoice::Every, "a");
    inputs.settle();
    s.set_ports(vec![seaboard(), volt()]);
    s.release_listing();
    inputs.settle();
    let mut log = s.log();
    log.sort();
    assert_eq!(log, ["open ID-SEA", "open ID-VOLT"]);
    assert_eq!(s.open_now(), ["ID-SEA", "ID-VOLT"]);
}

#[test]
fn listing_runs_off_the_callers_thread() {
    let (s, inputs) = stand_in(vec![volt()]);
    let heard = Heard::default();
    let l = heard.listen(&inputs, MidiChoice::Every, "a");
    inputs.settle();
    let here = std::thread::current().id();
    assert!(s.last_listing_thread().is_some_and(|t| t != here));
    drop(l);
    inputs.settle();
    // With the listing blocked, listen and drop both return.
    s.block_listing();
    let l = heard.listen(&inputs, MidiChoice::Every, "b");
    inputs.settle();
    drop(l);
    inputs.settle();
    s.release_listing();
    inputs.settle();
}

#[test]
fn a_second_listener_is_refused_while_one_lives() {
    let (_s, inputs) = stand_in(vec![]);
    let heard = Heard::default();
    let l = heard.listen(&inputs, MidiChoice::Every, "a");
    assert!(
        inputs
            .listen(MidiChoice::Every, |_: &MidiEvent<'_>| {}, |_| {})
            .is_err()
    );
    drop(l);
    let again = heard.listen(&inputs, MidiChoice::Every, "b");
    drop(again);
    inputs.settle();
}

#[test]
fn one_thread_holds_an_input() {
    let (s, inputs) = stand_in(vec![seaboard()]);
    s.block_open("ID-SEA");
    let heard = Heard::default();
    let l = heard.listen(&inputs, MidiChoice::Every, "a");
    inputs.settle();
    drop(l);
    inputs.settle();
    let _l2 = heard.listen(&inputs, MidiChoice::Every, "b");
    inputs.settle();
    assert_eq!(opens_in(&s.log()), 1);
    s.release_open("ID-SEA", Ok(()));
    inputs.settle();
}

#[test]
fn a_taken_over_open_is_heard_by_the_new_listener_only() {
    let (s, inputs) = stand_in(vec![seaboard()]);
    s.block_open("ID-SEA");
    let heard = Heard::default();
    let l = heard.listen(&inputs, MidiChoice::Every, "a");
    inputs.settle();
    drop(l);
    inputs.settle();
    let _l2 = heard.listen(&inputs, MidiChoice::Every, "b");
    inputs.settle();
    s.release_open("ID-SEA", Ok(()));
    inputs.settle();
    assert!(s.send("ID-SEA", 0, &[0x90, 20, 127]));
    let all = heard.all();
    assert!(all.iter().any(|h| h.starts_with("b Listening")), "{all:?}");
    assert!(
        all.iter().any(|h| h.starts_with("b message ID-SEA")),
        "{all:?}"
    );
    assert!(!all.iter().any(|h| h.starts_with("a ")), "{all:?}");
    assert_eq!(opens_in(&s.log()), 1);
}

#[test]
fn a_blocked_open_that_returns_after_keying_is_off_closes_at_once() {
    let (s, inputs) = stand_in(vec![seaboard()]);
    s.block_open("ID-SEA");
    let heard = Heard::default();
    let l = heard.listen(&inputs, MidiChoice::Every, "a");
    inputs.settle();
    drop(l);
    inputs.settle();
    s.release_open("ID-SEA", Ok(()));
    inputs.settle();
    assert_eq!(s.log(), ["open ID-SEA", "close ID-SEA"]);
    assert!(!s.send("ID-SEA", 0, &[0x90, 20, 127]));
    assert!(heard.all().is_empty(), "{:?}", heard.all());
}

#[test]
fn an_ended_listener_is_let_go() {
    let (s, inputs) = stand_in(vec![seaboard(), volt()]);
    s.block_open("ID-SEA");
    let held = Arc::new(());
    let (a, b) = (Arc::clone(&held), Arc::clone(&held));
    let l = inputs
        .listen(
            MidiChoice::Every,
            move |_: &MidiEvent<'_>| {
                let _ = &a;
            },
            move |_| {
                let _ = &b;
            },
        )
        .expect("listen");
    inputs.settle();
    drop(l);
    inputs.settle();
    assert_eq!(Arc::strong_count(&held), 1);
    s.release_open("ID-SEA", Ok(()));
    inputs.settle();
}

#[test]
fn an_input_is_not_opened_again_until_its_close_is_done() {
    let (s, inputs) = stand_in(vec![volt()]);
    let heard = Heard::default();
    let l = heard.listen(&inputs, MidiChoice::Every, "a");
    inputs.settle();
    s.block_close("ID-VOLT");
    drop(l);
    inputs.settle();
    let _l2 = heard.listen(&inputs, MidiChoice::Every, "b");
    inputs.settle();
    assert_eq!(s.log(), ["open ID-VOLT", "close ID-VOLT"]);
    s.release_close("ID-VOLT");
    inputs.settle();
    assert_eq!(s.log(), ["open ID-VOLT", "close ID-VOLT", "open ID-VOLT"]);
    assert_eq!(s.open_now(), ["ID-VOLT"]);
}

/// A new listener opens no other input while an ended listener's input
/// is still closing: never two open at once across a new choice.
#[test]
fn a_new_listener_opens_nothing_until_the_old_close_is_done() {
    let (s, inputs) = stand_in(vec![volt(), seaboard()]);
    let heard = Heard::default();
    let l = heard.listen(&inputs, MidiChoice::Only(vec!["ID-VOLT".into()]), "a");
    inputs.settle();
    s.block_close("ID-VOLT");
    drop(l);
    inputs.settle();
    let _l2 = heard.listen(&inputs, MidiChoice::Only(vec!["ID-SEA".into()]), "b");
    inputs.settle();
    assert_eq!(s.log(), ["open ID-VOLT", "close ID-VOLT"]);
    s.release_close("ID-VOLT");
    inputs.settle();
    assert_eq!(s.log(), ["open ID-VOLT", "close ID-VOLT", "open ID-SEA"]);
    assert_eq!(s.open_now(), ["ID-SEA"]);
}

/// The wait is bounded: a close that never returns holds the new open
/// for CLOSE_WAIT, then the next tick opens it.
#[test]
fn a_stuck_old_close_holds_a_new_open_for_the_bound_only() {
    let (s, inputs) = stand_in(vec![volt(), seaboard()]);
    let heard = Heard::default();
    let l = heard.listen(&inputs, MidiChoice::Only(vec!["ID-VOLT".into()]), "a");
    inputs.settle();
    s.block_close("ID-VOLT");
    drop(l);
    inputs.settle();
    let _l2 = heard.listen(&inputs, MidiChoice::Only(vec!["ID-SEA".into()]), "b");
    inputs.settle();
    // A tick before the bound opens nothing.
    s.pass(CLOSE_WAIT / 2);
    inputs.tick();
    assert_eq!(opens_in(&s.log()), 1, "{:?}", s.log());
    s.pass(CLOSE_WAIT);
    inputs.tick();
    assert_eq!(s.log(), ["open ID-VOLT", "close ID-VOLT", "open ID-SEA"]);
    assert!(heard.all().iter().any(|h| h.starts_with("b Listening")));
    s.release_close("ID-VOLT");
    inputs.settle();
    assert_eq!(s.open_now(), ["ID-SEA"]);
}

/// An open an ended listener abandoned is waited for too, and its
/// failure wakes the new listener.
#[test]
fn an_abandoned_open_that_fails_lets_the_new_listener_open() {
    let (s, inputs) = stand_in(vec![volt(), seaboard()]);
    s.block_open("ID-VOLT");
    let heard = Heard::default();
    let l = heard.listen(&inputs, MidiChoice::Only(vec!["ID-VOLT".into()]), "a");
    inputs.settle();
    drop(l);
    inputs.settle();
    let _l2 = heard.listen(&inputs, MidiChoice::Only(vec!["ID-SEA".into()]), "b");
    inputs.settle();
    assert_eq!(s.log(), ["open ID-VOLT"]);
    let why = OpenFailure {
        kind: FailureKind::Other,
        text: "refused".into(),
    };
    s.release_open("ID-VOLT", Err(why));
    inputs.settle();
    assert_eq!(s.log(), ["open ID-VOLT", "open ID-SEA"]);
    assert_eq!(s.open_now(), ["ID-SEA"]);
}

/// One listener's own closes never hold its own opens.
#[test]
fn a_listeners_own_close_does_not_hold_its_opens() {
    let (s, inputs) = stand_in(vec![volt()]);
    let heard = Heard::default();
    let _l = heard.listen(&inputs, MidiChoice::Automatic, "a");
    inputs.settle();
    assert_eq!(s.open_now(), ["ID-VOLT"]);
    // A known adapter arrives: the other input closes (blocked) and the
    // adapter opens at once.
    s.block_close("ID-VOLT");
    s.set_ports(vec![volt(), ctr2()]);
    inputs.tick();
    // The close and the open run on two threads, in either order.
    let mut log = s.log();
    log.sort();
    assert_eq!(log, ["close ID-VOLT", "open ID-CTR2", "open ID-VOLT"]);
    s.release_close("ID-VOLT");
    inputs.settle();
    assert_eq!(s.open_now(), ["ID-CTR2"]);
}

#[test]
fn dropping_the_listener_closes_every_input() {
    let (s, inputs) = stand_in(vec![volt(), seaboard()]);
    let heard = Heard::default();
    let l = heard.listen(&inputs, MidiChoice::Every, "a");
    inputs.settle();
    assert_eq!(s.open_now().len(), 2);
    drop(l);
    inputs.settle();
    assert!(s.open_now().is_empty());
}

#[test]
fn dropping_waits_for_nothing() {
    let (s, inputs) = stand_in(vec![volt(), seaboard()]);
    s.block_open("ID-SEA");
    let heard = Heard::default();
    let l = heard.listen(&inputs, MidiChoice::Every, "a");
    inputs.settle();
    s.block_close("ID-VOLT");
    // Returns, with one open and one close blocked.
    drop(l);
    inputs.settle();
    s.release_close("ID-VOLT");
    s.release_open("ID-SEA", Ok(()));
    inputs.settle();
    assert!(s.open_now().is_empty());
}

#[test]
fn a_message_carries_its_port_and_bounded_time() {
    let (s, inputs) = stand_in(vec![ctr2()]);
    /// Port, bounded time, arrival, stamp.
    type Got = (MidiPort, Instant, Instant, u64);
    let got: Arc<Mutex<Vec<Got>>> = Arc::default();
    let g = Arc::clone(&got);
    let _l = inputs
        .listen(
            MidiChoice::Automatic,
            move |e: &MidiEvent<'_>| {
                lock(&g).push((e.port.clone(), e.at, e.arrived, e.stamp_us));
            },
            |_| {},
        )
        .expect("listen");
    inputs.settle();
    let t0 = s.now();
    s.send("ID-CTR2", 1_000_000, &[0x90, 20, 127]);
    s.pass(Duration::from_millis(70));
    s.send("ID-CTR2", 1_060_000, &[0x90, 20, 0]);
    let got = lock(&got).clone();
    assert_eq!(got.len(), 2);
    assert_eq!(got[0].0, ctr2());
    assert_eq!((got[0].1, got[0].2), (t0, t0));
    assert_eq!(got[1].1, t0 + Duration::from_micros(60_000));
    assert_eq!(got[1].2, t0 + Duration::from_millis(70));
    assert_eq!(got[1].3, 1_060_000);
}

#[test]
fn no_message_is_delivered_after_close() {
    let (s, inputs) = stand_in(vec![volt()]);
    let heard = Heard::default();
    let l = heard.listen(&inputs, MidiChoice::Every, "a");
    inputs.settle();
    s.block_close("ID-VOLT");
    drop(l);
    inputs.settle();
    // The input is still open in the stand-in, but no one hears it.
    assert!(s.send("ID-VOLT", 0, &[0x90, 20, 127]));
    assert!(!heard.all().iter().any(|h| h.contains("message")));
    s.release_close("ID-VOLT");
    inputs.settle();
}

#[test]
fn the_watch_ticks_by_hand_and_says_the_limit() {
    let (s, inputs) = stand_in(vec![seaboard()]);
    s.block_open("ID-SEA");
    let heard = Heard::default();
    let _l = heard.listen(&inputs, MidiChoice::Automatic, "a");
    inputs.settle();
    for _ in 0..30 {
        s.pass(WATCH_EVERY);
        inputs.tick();
    }
    let all = heard.all();
    assert!(all.iter().any(|h| h.contains("GaveUp")), "{all:?}");
    assert_eq!(opens_in(&s.log()), 1);
    s.release_open("ID-SEA", Ok(()));
    inputs.settle();
    assert!(heard.all().iter().any(|h| h.contains("Listening")));
}

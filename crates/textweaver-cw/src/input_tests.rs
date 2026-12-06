//! Tests of the key sources: the merge, the key and mouse adapters and
//! the judge of key releases. Times are plain numbers.

use super::*;

#[test]
fn the_tinymidi_and_ctr2_notes_map_to_contacts() {
    let m = MidiMap::default();
    // Note on and note off, channel 1 (the CTR2's).
    assert_eq!(m.contact(&[0x90, 20, 127]), Some((Input::Dit, true)));
    assert_eq!(m.contact(&[0x80, 20, 0]), Some((Input::Dit, false)));
    assert_eq!(m.contact(&[0x90, 21, 100]), Some((Input::Dah, true)));
    // A note on with velocity 0 is a note off.
    assert_eq!(m.contact(&[0x90, 21, 0]), Some((Input::Dah, false)));
    // Extended paddle mode: the straight key; PTT is ignored.
    assert_eq!(m.contact(&[0x90, 30, 127]), Some((Input::Straight, true)));
    assert_eq!(m.contact(&[0x90, 31, 127]), None);
    // Any channel by default.
    assert_eq!(m.contact(&[0x95, 20, 1]), Some((Input::Dit, true)));
    // Knobs (controllers) and other notes are not contacts.
    assert_eq!(m.contact(&[0xB0, 100, 65]), None);
    assert_eq!(m.contact(&[0x90, 60, 127]), None);
    assert_eq!(m.contact(&[0x90]), None);
    assert_eq!(m.contact(&[]), None);
}

#[test]
fn channel_one_only_when_set() {
    let m = MidiMap {
        channel: 1,
        ..MidiMap::default()
    };
    assert_eq!(m.contact(&[0x90, 20, 127]), Some((Input::Dit, true)));
    assert_eq!(m.contact(&[0x91, 20, 127]), None);
}

#[test]
fn extended_btn_notes_come_from_the_settings() {
    // CTR2 Extended BTN mode moves the paddles to 96 and 97.
    let m = MidiMap {
        dit: 96,
        dah: 97,
        straight: 98,
        channel: 1,
        swap: false,
    };
    assert_eq!(m.contact(&[0x90, 96, 127]), Some((Input::Dit, true)));
    assert_eq!(m.contact(&[0x80, 97, 64]), Some((Input::Dah, false)));
    assert_eq!(m.contact(&[0x90, 98, 127]), Some((Input::Straight, true)));
    // The old notes are now buttons, not paddles.
    assert_eq!(m.contact(&[0x90, 20, 127]), None);
}

#[test]
fn swapping_swaps_dit_and_dah_only() {
    let m = MidiMap {
        swap: true,
        ..MidiMap::default()
    };
    assert_eq!(m.contact(&[0x90, 20, 127]), Some((Input::Dah, true)));
    assert_eq!(m.contact(&[0x90, 21, 127]), Some((Input::Dit, true)));
    assert_eq!(m.contact(&[0x90, 30, 127]), Some((Input::Straight, true)));
}

#[test]
fn keyboard_adapters_map_down_and_up_keys() {
    assert_eq!(AdapterKey::LeftControl.contact(false), Input::Dit);
    assert_eq!(AdapterKey::RightControl.contact(false), Input::Dah);
    assert_eq!(AdapterKey::LeftBracket.contact(false), Input::Dit);
    assert_eq!(AdapterKey::RightBracket.contact(false), Input::Dah);
    assert_eq!(AdapterKey::LeftControl.contact(true), Input::Dah);
    assert_eq!(AdapterKey::RightBracket.contact(true), Input::Dit);
    assert_eq!(AdapterKey::LeftBracket.name(), KeyName::BRACKET_LEFT);
}

// The merge.

fn limit(kind: SourceKind) -> f64 {
    match kind {
        SourceKind::Keys | SourceKind::Mouse => 10_000.0,
        _ => 60_000.0,
    }
}

#[test]
fn merge_two_sources_keep_one_contact_closed() {
    let mut m = ContactMerge::new();
    let (a, b) = (m.add(SourceKind::Keys), m.add(SourceKind::Midi));
    assert_eq!(m.set(a, Input::Dit, true, 0.0), Some(true));
    assert_eq!(m.set(b, Input::Dit, true, 5.0), None);
    assert_eq!(m.set(a, Input::Dit, false, 10.0), None, "b still holds it");
    assert!(m.closed(Input::Dit));
    assert_eq!(m.set(b, Input::Dit, false, 20.0), Some(false));
    assert!(!m.closed(Input::Dit));
}

#[test]
fn merge_repeated_down_and_stray_up_change_nothing() {
    let mut m = ContactMerge::new();
    let a = m.add(SourceKind::Keys);
    assert_eq!(m.set(a, Input::Dah, false, 0.0), None, "a stray up");
    assert_eq!(m.set(a, Input::Dah, true, 1.0), Some(true));
    assert_eq!(m.set(a, Input::Dah, true, 2.0), None, "a repeat");
    assert_eq!(m.set(a, Input::Dah, false, 3.0), Some(false));
    assert_eq!(m.set(a, Input::Dah, false, 4.0), None);
}

#[test]
fn merge_edges_alternate_for_every_short_script() {
    // Every script of up to six steps from two sources on one contact.
    let steps = [(0usize, true), (0, false), (1, true), (1, false)];
    let mut scripts: Vec<Vec<(usize, bool)>> = Vec::new();
    for len in 0..=6u32 {
        for n in 0..4usize.pow(len) {
            let mut rest = n;
            let script = (0..len)
                .map(|_| {
                    let st = steps[rest % 4];
                    rest /= 4;
                    st
                })
                .collect();
            scripts.push(script);
        }
    }
    for script in &scripts {
        let mut m = ContactMerge::new();
        let ids = [m.add(SourceKind::Keys), m.add(SourceKind::Mouse)];
        let mut last = false;
        for (t, (who, down)) in script.iter().enumerate() {
            if let Some(edge) = m.set(ids[*who], Input::Dit, *down, t as f64) {
                assert_ne!(edge, last, "{script:?}");
                last = edge;
            }
            assert_eq!(last, m.closed(Input::Dit), "{script:?}");
        }
    }
}

#[test]
fn merge_release_all_opens_only_what_no_one_else_holds() {
    let mut m = ContactMerge::new();
    let (a, b) = (m.add(SourceKind::Keys), m.add(SourceKind::Mouse));
    m.set(a, Input::Dit, true, 0.0);
    m.set(a, Input::Dah, true, 0.0);
    m.set(b, Input::Dah, true, 0.0);
    assert_eq!(m.release_all(a), vec![Input::Dit]);
    assert!(m.closed(Input::Dah));
    assert!(m.release_all(a).is_empty());
}

#[test]
fn merge_remove_releases_and_forgets() {
    let mut m = ContactMerge::new();
    let a = m.add(SourceKind::Midi);
    m.set(a, Input::Straight, true, 0.0);
    assert_eq!(m.remove(a), vec![Input::Straight]);
    assert!(!m.closed(Input::Straight));
    assert_eq!(m.set(a, Input::Dit, true, 1.0), None, "a forgotten source");
    assert!(!m.closed(Input::Dit));
    let b = m.add(SourceKind::Midi);
    assert_ne!(a, b, "an id is never used twice");
}

#[test]
fn merge_expire_opens_old_holds_and_names_the_kind() {
    let mut m = ContactMerge::new();
    let (a, b) = (m.add(SourceKind::Keys), m.add(SourceKind::Mouse));
    m.set(a, Input::Dit, true, 0.0);
    m.set(b, Input::Dit, true, 5_000.0);
    assert!(m.expire(9_999.0, limit).is_empty());
    let cut = m.expire(10_000.0, limit);
    assert_eq!(
        cut,
        vec![Expired {
            kind: SourceKind::Keys,
            input: Input::Dit,
            edge: false,
        }]
    );
    let cut = m.expire(15_000.0, limit);
    assert_eq!(cut.len(), 1);
    assert_eq!(cut[0].kind, SourceKind::Mouse);
    assert!(cut[0].edge, "nobody holds it now");
}

#[test]
fn merge_each_kind_has_its_own_limit() {
    let mut m = ContactMerge::new();
    let (keys, midi) = (m.add(SourceKind::Keys), m.add(SourceKind::Midi));
    m.set(keys, Input::Dit, true, 0.0);
    m.set(midi, Input::Dah, true, 0.0);
    let cut = m.expire(11_000.0, limit);
    assert_eq!(cut.len(), 1);
    assert_eq!(cut[0].kind, SourceKind::Keys);
    assert!(m.closed(Input::Dah));
    let cut = m.expire(61_000.0, limit);
    assert_eq!(cut.len(), 1);
    assert_eq!(cut[0].kind, SourceKind::Midi);
    assert!(!m.closed(Input::Dah));
}

#[test]
fn merge_repeated_down_restarts_the_hold() {
    let mut m = ContactMerge::new();
    let a = m.add(SourceKind::Keys);
    m.set(a, Input::Dit, true, 0.0);
    m.set(a, Input::Dit, true, 8_000.0);
    assert!(m.expire(12_000.0, limit).is_empty());
    assert_eq!(m.next_expiry(limit), Some(18_000.0));
}

#[test]
fn merge_next_expiry_is_the_oldest_hold() {
    let mut m = ContactMerge::new();
    assert_eq!(m.next_expiry(limit), None);
    let (a, b) = (m.add(SourceKind::Midi), m.add(SourceKind::Keys));
    m.set(a, Input::Dit, true, 0.0);
    m.set(b, Input::Dah, true, 1_000.0);
    assert_eq!(m.next_expiry(limit), Some(11_000.0));
    m.set(b, Input::Dah, false, 2_000.0);
    assert_eq!(m.next_expiry(limit), Some(60_000.0));
}

// Key names and maps.

#[test]
fn key_names_accept_the_list_and_refuse_the_rest() {
    for k in KeyName::all() {
        assert_eq!(KeyName::parse(k.as_str()), Ok(*k));
    }
    assert_eq!(KeyName::all().len(), 26 + 10 + 11 + 5 + 8 + 24 + 2);
    assert_eq!(
        KeyName::parse(" keyz "),
        Ok(KeyName::parse("KeyZ").unwrap())
    );
    for refused in [
        "Escape",
        "ShiftLeft",
        "ShiftRight",
        "AltLeft",
        "AltRight",
        "MetaLeft",
        "MetaRight",
        "ContextMenu",
        "Insert",
        "CapsLock",
        "NumLock",
        "ScrollLock",
        "Numpad5",
        "NumpadEnter",
    ] {
        assert_eq!(
            KeyName::parse(refused),
            Err(KeyNameError::Refused),
            "{refused}"
        );
    }
    for unknown in ["Banana", "", "F25", "F0", "Key", "KeyAB", "Digit10"] {
        assert_eq!(
            KeyName::parse(unknown),
            Err(KeyNameError::Unknown),
            "{unknown}"
        );
    }
    assert!(KeyName::CONTROL_LEFT.is_control());
    assert!(!KeyName::BRACKET_LEFT.is_control());
}

#[test]
fn key_presets_match_the_four_keys_of_today() {
    let m = KeyMap::control_and_brackets(false);
    for key in [
        AdapterKey::LeftControl,
        AdapterKey::RightControl,
        AdapterKey::LeftBracket,
        AdapterKey::RightBracket,
    ] {
        assert_eq!(m.contact(key.name()), Some(key.contact(false)), "{key:?}");
    }
    assert_eq!(KeyMap::control(false).contact(KeyName::BRACKET_LEFT), None);
    assert_eq!(
        KeyMap::brackets(false).contact(KeyName::BRACKET_RIGHT),
        Some(Input::Dah)
    );
    assert!(KeyMap::control(false).has_control());
    assert!(!KeyMap::brackets(false).has_control());
    assert_eq!(
        KeyMap::control_and_brackets(false).without_control(),
        KeyMap::brackets(false)
    );
    assert!(KeyMap::control(false).without_control().is_empty());
}

#[test]
fn key_map_swap_moves_dit_and_dah_not_straight() {
    let space = KeyName::parse("Space").unwrap();
    let m = KeyMap {
        straight: vec![space],
        ..KeyMap::brackets(true)
    };
    assert_eq!(m.contact(KeyName::BRACKET_LEFT), Some(Input::Dah));
    assert_eq!(m.contact(KeyName::BRACKET_RIGHT), Some(Input::Dit));
    assert_eq!(m.contact(space), Some(Input::Straight));
}

#[test]
fn key_named_twice_keys_the_first_contact() {
    let z = KeyName::parse("KeyZ").unwrap();
    let m = KeyMap {
        dit: vec![],
        dah: vec![z],
        straight: vec![z],
        swap: false,
    };
    assert_eq!(m.contact(z), Some(Input::Dah));
    assert_eq!(m.shared(), vec![z]);
    assert!(KeyMap::control_and_brackets(false).shared().is_empty());
}

// The key adapter.

const NONE: KeyMods = KeyMods {
    alt: false,
    control: false,
    meta: false,
};

fn adapter() -> KeyAdapter {
    let mut a = KeyAdapter::new();
    a.set_map(Some(KeyMap::control_and_brackets(false)));
    a
}

fn press(a: &mut KeyAdapter, k: KeyName) -> (KeyVerdict, Option<(Input, bool)>) {
    a.event(Some(k), KeyPhase::Press, NONE)
}

fn release(a: &mut KeyAdapter, k: KeyName) -> (KeyVerdict, Option<(Input, bool)>) {
    a.event(Some(k), KeyPhase::Release, NONE)
}

#[test]
fn key_adapter_press_repeat_release() {
    let mut a = adapter();
    let k = KeyName::BRACKET_LEFT;
    assert_eq!(
        press(&mut a, k),
        (KeyVerdict::Taken, Some((Input::Dit, true)))
    );
    assert_eq!(
        a.event(Some(k), KeyPhase::Repeat, NONE),
        (KeyVerdict::Taken, None)
    );
    // A press of a key already taken counts as a repeat.
    assert_eq!(press(&mut a, k), (KeyVerdict::Taken, None));
    assert_eq!(
        release(&mut a, k),
        (KeyVerdict::Taken, Some((Input::Dit, false)))
    );
    // Keys that are not chosen work as always.
    let q = KeyName::parse("KeyQ").unwrap();
    assert_eq!(press(&mut a, q), (KeyVerdict::Pass, None));
    assert_eq!(
        a.event(None, KeyPhase::Press, NONE),
        (KeyVerdict::Pass, None)
    );
}

#[test]
fn key_adapter_a_repeat_of_an_untaken_key_is_taken_and_keys_nothing() {
    let mut a = adapter();
    let k = KeyName::BRACKET_RIGHT;
    assert_eq!(
        a.event(Some(k), KeyPhase::Repeat, NONE),
        (KeyVerdict::Taken, None)
    );
    assert_eq!(press(&mut a, k), (KeyVerdict::Taken, None), "still taken");
    assert_eq!(release(&mut a, k), (KeyVerdict::Taken, None));
    // Pressed afresh, it keys.
    assert_eq!(
        press(&mut a, k),
        (KeyVerdict::Taken, Some((Input::Dah, true)))
    );
}

#[test]
fn key_adapter_passes_a_chosen_key_with_alt_meta_or_plain_control() {
    let mut a = adapter();
    let k = KeyName::BRACKET_LEFT;
    for mods in [
        KeyMods { alt: true, ..NONE },
        KeyMods { meta: true, ..NONE },
        KeyMods {
            control: true,
            ..NONE
        },
    ] {
        assert_eq!(
            a.event(Some(k), KeyPhase::Press, mods),
            (KeyVerdict::Pass, None)
        );
        assert_eq!(a.event(Some(k), KeyPhase::Release, mods).1, None);
    }
    // A Control key that is not chosen, held: the bracket is a shortcut.
    let mut a = KeyAdapter::new();
    a.set_map(Some(KeyMap::brackets(false)));
    assert_eq!(
        press(&mut a, KeyName::CONTROL_LEFT),
        (KeyVerdict::Pass, None)
    );
    assert_eq!(press(&mut a, k).0, KeyVerdict::Pass);
}

#[test]
fn key_adapter_shift_makes_no_difference() {
    // Shift is no modifier here at all: the event keys as it is.
    let mut a = adapter();
    assert_eq!(
        press(&mut a, KeyName::BRACKET_LEFT),
        (KeyVerdict::Taken, Some((Input::Dit, true)))
    );
}

#[test]
fn key_adapter_clears_control_only_while_a_control_contact_is_down() {
    let mut a = adapter();
    let s = KeyName::parse("KeyS").unwrap();
    let ctrl = KeyMods {
        control: true,
        ..NONE
    };
    assert_eq!(a.event(Some(s), KeyPhase::Press, ctrl).0, KeyVerdict::Pass);
    press(&mut a, KeyName::CONTROL_LEFT);
    assert_eq!(
        a.event(Some(s), KeyPhase::Press, ctrl).0,
        KeyVerdict::PassWithoutControl
    );
    // The other Control key, chosen too, is a contact, not a modifier: a
    // bracket pressed now still keys.
    assert_eq!(
        a.event(Some(KeyName::BRACKET_RIGHT), KeyPhase::Press, ctrl),
        (KeyVerdict::Taken, Some((Input::Dah, true)))
    );
    release(&mut a, KeyName::CONTROL_LEFT);
    assert_eq!(a.event(Some(s), KeyPhase::Press, ctrl).0, KeyVerdict::Pass);
}

#[test]
fn key_adapter_takes_the_release_after_the_map_is_gone() {
    let mut a = adapter();
    let space = KeyName::parse("Space").unwrap();
    a.set_map(Some(KeyMap {
        straight: vec![space],
        ..KeyMap::default()
    }));
    assert_eq!(press(&mut a, space).1, Some((Input::Straight, true)));
    a.set_map(None);
    assert!(!a.live());
    assert_eq!(release(&mut a, space), (KeyVerdict::Taken, None));
    // Afterwards Space is an ordinary key.
    assert_eq!(press(&mut a, space), (KeyVerdict::Pass, None));
    assert_eq!(release(&mut a, space), (KeyVerdict::Pass, None));
}

#[test]
fn key_adapter_two_keys_one_contact() {
    let mut a = adapter();
    assert_eq!(
        press(&mut a, KeyName::CONTROL_LEFT).1,
        Some((Input::Dit, true))
    );
    assert_eq!(
        press(&mut a, KeyName::BRACKET_LEFT).1,
        Some((Input::Dit, true))
    );
    assert_eq!(release(&mut a, KeyName::CONTROL_LEFT).1, None);
    assert_eq!(
        release(&mut a, KeyName::BRACKET_LEFT).1,
        Some((Input::Dit, false))
    );
}

#[test]
fn key_adapter_forgets_on_focus_loss() {
    let mut a = adapter();
    press(&mut a, KeyName::BRACKET_LEFT);
    a.forget();
    // Its release, heard later, is still the release of a chosen key.
    assert_eq!(
        release(&mut a, KeyName::BRACKET_LEFT),
        (KeyVerdict::Taken, None)
    );
    assert_eq!(
        press(&mut a, KeyName::BRACKET_LEFT).1,
        Some((Input::Dit, true))
    );
}

#[test]
fn key_adapter_altgr_opens_and_frees_left_control() {
    let mut a = adapter();
    assert_eq!(a.alt_graph(), None, "nothing taken");
    press(&mut a, KeyName::CONTROL_LEFT);
    assert_eq!(a.alt_graph(), Some((Input::Dit, false)));
    // The character AltGr types keeps its Control modifier.
    let ctrl_alt = KeyMods {
        alt: true,
        control: true,
        meta: false,
    };
    assert_eq!(a.event(None, KeyPhase::Press, ctrl_alt).0, KeyVerdict::Pass);
    // Left Control's release is handed on.
    assert_eq!(
        release(&mut a, KeyName::CONTROL_LEFT),
        (KeyVerdict::Pass, None)
    );
}

// The mouse adapter.

#[test]
fn mouse_buttons_and_swap() {
    assert_eq!(mouse_contact(MouseButton::Left, false), Input::Dit);
    assert_eq!(mouse_contact(MouseButton::Right, false), Input::Dah);
    assert_eq!(mouse_contact(MouseButton::Middle, false), Input::Straight);
    assert_eq!(mouse_contact(MouseButton::Left, true), Input::Dah);
    assert_eq!(mouse_contact(MouseButton::Right, true), Input::Dit);
    assert_eq!(mouse_contact(MouseButton::Middle, true), Input::Straight);
    let mut m = MouseAdapter::new();
    assert_eq!(m.button(Some(MouseButton::Left), true), (false, vec![]));
    m.set_on(Some(true));
    assert_eq!(
        m.button(Some(MouseButton::Left), true),
        (true, vec![(Input::Dah, true)])
    );
    assert_eq!(
        m.button(Some(MouseButton::Left), false),
        (true, vec![(Input::Dah, false)])
    );
}

#[test]
fn mouse_up_for_an_unheld_button_opens_all() {
    let mut m = MouseAdapter::new();
    m.set_on(Some(false));
    m.button(Some(MouseButton::Left), true);
    m.button(Some(MouseButton::Middle), true);
    let (taken, mut opened) = m.button(Some(MouseButton::Right), false);
    opened.sort_by_key(|(i, _)| slot(*i));
    assert!(taken);
    assert_eq!(opened, vec![(Input::Dit, false), (Input::Straight, false)]);
    m.button(Some(MouseButton::Left), true);
    assert_eq!(m.button(None, false), (true, vec![(Input::Dit, false)]));
}

#[test]
fn mouse_seen_opens_what_is_no_longer_down() {
    let mut m = MouseAdapter::new();
    m.set_on(Some(false));
    m.button(Some(MouseButton::Left), true);
    m.button(Some(MouseButton::Right), true);
    assert!(m.seen([true, true, false]).is_empty());
    assert_eq!(m.seen([false, true, false]), vec![(Input::Dit, false)]);
    assert_eq!(
        m.button(Some(MouseButton::Right), false),
        (true, vec![(Input::Dah, false)])
    );
}

#[test]
fn mouse_takes_the_release_after_it_is_turned_off() {
    let mut m = MouseAdapter::new();
    m.set_on(Some(false));
    m.button(Some(MouseButton::Middle), true);
    m.set_on(None);
    assert_eq!(m.button(Some(MouseButton::Middle), false), (true, vec![]));
    // Then the button is the mouse's again.
    assert_eq!(m.button(Some(MouseButton::Middle), true), (false, vec![]));
    assert_eq!(m.button(Some(MouseButton::Middle), false), (false, vec![]));
    m.set_on(Some(false));
    m.button(Some(MouseButton::Left), true);
    m.forget();
    assert!(m.seen([false; 3]).is_empty(), "forgotten");
}

// The judge.

#[test]
fn judge_a_press_with_its_release_waiting_is_a_pair() {
    let mut j = ReleaseJudge::new(Releases::Unproven);
    assert!(j.press(KeyName::BRACKET_LEFT, 0.0, true));
    assert_eq!(j.after_held(true), Held::Pair);
    assert_eq!(j.verdict(), Releases::Unproven);
}

#[test]
fn judge_a_press_followed_by_another_event_is_a_press() {
    let mut j = ReleaseJudge::new(Releases::Unproven);
    assert!(j.press(KeyName::BRACKET_LEFT, 0.0, true));
    assert_eq!(j.after_held(false), Held::Press);
    assert!(
        !j.press(KeyName::BRACKET_RIGHT, 5.0, false),
        "nothing waiting"
    );
}

#[test]
fn judge_a_release_sooner_than_15_ms_is_a_pair() {
    let mut j = ReleaseJudge::new(Releases::Unproven);
    for t in [0.0, 100.0] {
        j.press(KeyName::BRACKET_LEFT, t, false);
        j.release(KeyName::BRACKET_LEFT, t + 14.0);
    }
    assert_eq!(j.verdict(), Releases::Unproven);
    j.press(KeyName::BRACKET_LEFT, 200.0, false);
    j.release(KeyName::BRACKET_LEFT, 200.0);
    assert_eq!(j.verdict(), Releases::NotReal, "the third pair");
}

#[test]
fn judge_three_pairs_and_no_proof_refuse() {
    let mut j = ReleaseJudge::new(Releases::Unproven);
    for i in 0..3 {
        assert_eq!(j.verdict(), Releases::Unproven);
        assert!(j.press(KeyName::BRACKET_RIGHT, f64::from(i) * 40.0, true));
        j.after_held(true);
    }
    assert_eq!(j.verdict(), Releases::NotReal);
}

#[test]
fn judge_one_real_release_proves_for_the_run() {
    let mut j = ReleaseJudge::new(Releases::Unproven);
    j.press(KeyName::BRACKET_LEFT, 0.0, false);
    j.release(KeyName::BRACKET_LEFT, 120.0);
    assert_eq!(j.verdict(), Releases::Real);
    for i in 0..5 {
        let t = 200.0 + f64::from(i) * 10.0;
        j.press(KeyName::BRACKET_LEFT, t, false);
        j.release(KeyName::BRACKET_LEFT, t);
    }
    assert_eq!(j.verdict(), Releases::Real);
}

#[test]
fn judge_never_holds_back_once_the_verdict_is_in() {
    let mut j = ReleaseJudge::new(Releases::Unproven);
    j.press(KeyName::BRACKET_LEFT, 0.0, false);
    j.release(KeyName::BRACKET_LEFT, 100.0);
    assert!(!j.press(KeyName::BRACKET_LEFT, 200.0, true));
    let mut j = ReleaseJudge::new(Releases::NotReal);
    assert!(!j.press(KeyName::BRACKET_LEFT, 0.0, true));
}

#[test]
fn judge_swallows_until_the_keys_are_quiet_for_a_second() {
    let mut j = ReleaseJudge::new(Releases::Unproven);
    for i in 0..3 {
        j.press(KeyName::BRACKET_LEFT, f64::from(i) * 30.0, true);
        j.after_held(true);
    }
    assert_eq!(j.verdict(), Releases::NotReal);
    // The keyboard's repeat, every 30 ms: swallowed.
    for i in 3..40 {
        assert!(j.swallow(f64::from(i) * 30.0));
    }
    // Quiet for a second: the key types again, for good.
    assert!(!j.swallow(39.0 * 30.0 + 1000.0));
    assert!(!j.swallow(39.0 * 30.0 + 1010.0));
    let mut fresh = ReleaseJudge::new(Releases::Unproven);
    assert!(!fresh.swallow(0.0), "nothing refused yet");
}

/// A time that is not a number counts as the latest time seen: a hold
/// begun at it still expires, and a now of it cuts nothing early.
#[test]
fn merge_times_that_are_not_numbers_are_the_latest() {
    let mut m = ContactMerge::new();
    let a = m.add(SourceKind::Keys);
    m.set(a, Input::Dah, true, 1_000.0);
    m.set(a, Input::Dah, false, 1_100.0);
    m.set(a, Input::Dit, true, f64::NAN);
    assert!(m.closed(Input::Dit));
    assert_eq!(m.next_expiry(limit), Some(11_100.0));
    assert!(m.expire(f64::NAN, limit).is_empty());
    assert!(m.expire(f64::INFINITY, limit).is_empty());
    assert_eq!(m.expire(11_100.0, limit).len(), 1);
    assert!(!m.closed(Input::Dit));
}

/// A press or release at a time that is not a number never proves
/// releases real, and never ends the swallowing early.
#[test]
fn judge_times_that_are_not_numbers_prove_nothing() {
    let mut j = ReleaseJudge::new(Releases::Unproven);
    j.press(KeyName::BRACKET_LEFT, 500.0, false);
    j.release(KeyName::BRACKET_LEFT, f64::NAN);
    assert_eq!(j.verdict(), Releases::Unproven);
    let mut j = ReleaseJudge::new(Releases::Unproven);
    j.press(KeyName::BRACKET_LEFT, f64::NAN, false);
    j.release(KeyName::BRACKET_LEFT, 0.0);
    assert_eq!(j.verdict(), Releases::Unproven);
    let mut j = ReleaseJudge::new(Releases::Unproven);
    for i in 0..3 {
        j.press(KeyName::BRACKET_LEFT, f64::from(i) * 30.0, true);
        j.after_held(true);
    }
    assert_eq!(j.verdict(), Releases::NotReal);
    assert!(j.swallow(f64::NAN), "still within the quiet second");
}

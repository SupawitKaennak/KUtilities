use super::*;
#[test]
fn recording_filter_is_unique_and_samples_only_selected_keys() {
    let options = RecordingOptions {
        keys: vec![65, 65, 119],
        mouse_left: true,
        mouse_right: false,
        mouse_middle: false,
        mouse_move: false,
    };
    let codes = options.captured_codes();
    assert_eq!(codes, vec![1, 65, 119]);
    let mut visited = Vec::new();
    capture_changes(
        &codes,
        &mut [false; 256],
        |key| {
            visited.push(key);
            false
        },
        0,
        &mut Vec::new(),
    );
    assert_eq!(visited, vec![1, 65, 119]);
}
#[test]
fn failed_recording_initialization_does_not_leave_the_engine_busy() {
    let state = Arc::new(Automation::default());
    let worker = Arc::clone(&state);
    let _ = std::thread::spawn(move || {
        let _events = worker.events.lock().unwrap();
        panic!("poison test lock");
    })
    .join();
    let options = RecordingOptions {
        keys: vec![65],
        mouse_left: false,
        mouse_right: false,
        mouse_middle: false,
        mouse_move: false,
    };
    assert!(state.start_recording(options).is_err());
    assert_eq!(state.status().mode, "idle");
}
#[test]
fn edits_are_exclusive_and_release_the_mode_on_error() {
    let state = Arc::new(Automation::default());
    let editing = state.edit_guard().unwrap();
    assert!(state.start_playback(1, 0).is_err());
    assert!(state.clear().is_err());
    drop(editing);
    assert!(state.load("not-a-json.txt").is_err());
    assert_eq!(state.status().mode, "idle");
    assert!(state.start_playback(1, 0).is_err());
    assert_eq!(state.status().mode, "idle");
}
#[test]
fn recorder_filters_keyboard_and_mouse_and_accepts_middle_button() {
    let options = RecordingOptions {
        keys: vec![65],
        mouse_left: true,
        mouse_right: false,
        mouse_middle: true,
        mouse_move: false,
    };
    assert!(options.validate().is_ok());
    let mut keys = [false; 256];
    let mut events = Vec::new();
    // A, B and all mouse buttons are down: B and right click are not selected.
    capture_changes(
        &options.captured_codes(),
        &mut keys,
        |code| [1, 2, 4, 65, 66].contains(&code),
        10,
        &mut events,
    );
    assert_eq!(events.len(), 3);
    assert!(matches!(events[0].kind, EventKind::Mouse(1, true)));
    assert!(matches!(events[1].kind, EventKind::Mouse(4, true)));
    assert!(matches!(events[2].kind, EventKind::Key(65, true)));
    capture_changes(
        &options.captured_codes(),
        &mut keys,
        |_| false,
        20,
        &mut events,
    );
    assert_eq!(events.len(), 6);
    assert!(matches!(events[3].kind, EventKind::Mouse(1, false)));
    assert!(matches!(events[4].kind, EventKind::Mouse(4, false)));
    assert!(matches!(events[5].kind, EventKind::Key(65, false)));
    let mut invalid = options.clone();
    invalid.keys.push(119);
    assert!(invalid.validate().is_ok());
    invalid.keys.push(16);
    assert!(invalid.validate().is_err());
    invalid.keys.clear();
    invalid.mouse_left = false;
    invalid.mouse_middle = false;
    assert!(invalid.validate().is_err());
}
#[test]
fn records_mouse_already_held_and_preserves_hold_until_recording_stops() {
    let options = RecordingOptions {
        keys: vec![],
        mouse_left: true,
        mouse_right: false,
        mouse_middle: false,
        mouse_move: true,
    };
    let mut keys = [false; 256];
    keys[1] = true;
    keys[2] = true;
    let mut events = vec![Event {
        ms: 0,
        kind: EventKind::Move(10, 20),
    }];
    seed_held_mouse(&options, &keys, &mut events);
    events.push(Event {
        ms: 150,
        kind: EventKind::Move(20, 40),
    });
    finish_held_events(&mut events, 500);
    assert_eq!(events.len(), 4);
    assert!(matches!(events[1].kind, EventKind::Mouse(1, true)));
    assert!(matches!(events[3].kind, EventKind::Mouse(1, false)));
    assert_eq!(events[3].ms, 500);
}
#[test]
fn replay_holds_mouse_for_recorded_duration_and_releases_on_stop() {
    let state = Arc::new(Automation::default());
    let observed = Arc::new(Mutex::new(Vec::new()));
    let output = observed.clone();
    let started = Instant::now();
    let events = vec![
        Event {
            ms: 0,
            kind: EventKind::Mouse(1, true),
        },
        Event {
            ms: 120,
            kind: EventKind::Mouse(1, false),
        },
    ];
    state
        .replay_events(
            &events,
            |_, _| {},
            move |button, down| {
                output
                    .lock()
                    .unwrap()
                    .push((button, down, started.elapsed()));
                Ok(())
            },
            |_, _| {},
        )
        .unwrap();
    let observed = observed.lock().unwrap();
    assert_eq!(observed.len(), 2);
    assert_eq!((observed[0].0, observed[0].1), (1, true));
    assert_eq!((observed[1].0, observed[1].1), (1, false));
    assert!(observed[1].2.saturating_sub(observed[0].2) >= Duration::from_millis(100));
    drop(observed);
    let (tx, rx) = std::sync::mpsc::channel();
    let worker = state.clone();
    let thread = std::thread::spawn(move || {
        let events = vec![
            Event {
                ms: 0,
                kind: EventKind::Mouse(4, true),
            },
            Event {
                ms: 1000,
                kind: EventKind::Mouse(4, false),
            },
        ];
        worker
            .replay_events(
                &events,
                |_, _| {},
                move |button, down| {
                    tx.send((button, down)).unwrap();
                    Ok(())
                },
                |_, _| {},
            )
            .unwrap();
    });
    assert_eq!(rx.recv_timeout(Duration::from_secs(2)).unwrap(), (4, true));
    state.stop();
    assert_eq!(rx.recv_timeout(Duration::from_secs(2)).unwrap(), (4, false));
    thread.join().unwrap();
}
#[test]
fn failed_mouse_release_is_retried_during_cleanup() {
    let state = Automation::default();
    let mut calls = Vec::new();
    let events = vec![
        Event {
            ms: 0,
            kind: EventKind::Mouse(2, true),
        },
        Event {
            ms: 0,
            kind: EventKind::Mouse(2, false),
        },
    ];
    let result = state.replay_events(
        &events,
        |_, _| {},
        |button, down| {
            calls.push((button, down));
            if calls.len() == 2 {
                Err("input rejected".into())
            } else {
                Ok(())
            }
        },
        |_, _| {},
    );
    assert!(result.is_err());
    assert_eq!(calls, vec![(2, true), (2, false), (2, false)]);
}
#[test]
fn mouse_path_reports_drag_state_and_changes_revision_on_load_and_clear() {
    let file = std::env::temp_dir().join(format!("kutilities-path-{}.json", std::process::id()));
    std::fs::write(&file,br#"[{"ms":0,"kind":{"Move":[-100,25]}},{"ms":10,"kind":{"Mouse":[1,true]}},{"ms":20,"kind":{"Move":[20,45]}},{"ms":30,"kind":{"Mouse":[1,false]}},{"ms":40,"kind":{"Move":[30,-5]}}]"#).unwrap();
    let state = Automation::default();
    let before = state.status().revision;
    state.load(file.to_str().unwrap()).unwrap();
    assert!(state.status().revision > before);
    let points = state.mouse_path().unwrap();
    assert_eq!(points.len(), 3);
    assert_eq!(
        (points[0].x, points[0].y, points[0].ms, points[0].dragging),
        (-100, 25, 0, false)
    );
    assert_eq!(
        (points[1].x, points[1].y, points[1].dragging),
        (20, 45, true)
    );
    assert_eq!(
        (points[2].x, points[2].y, points[2].dragging),
        (30, -5, false)
    );
    let revision = state.status().revision;
    state.clear().unwrap();
    assert!(state.status().revision > revision);
    assert!(state.mouse_path().unwrap().is_empty());
    std::fs::remove_file(file).unwrap();
}
#[test]
fn f8_is_a_regular_recordable_key() {
    let options = RecordingOptions {
        keys: vec![119],
        mouse_left: false,
        mouse_right: false,
        mouse_middle: false,
        mouse_move: false,
    };
    assert!(options.validate().is_ok());
    let mut keys = [false; 256];
    let mut events = Vec::new();
    capture_changes(
        &options.captured_codes(),
        &mut keys,
        |code| code == 119,
        10,
        &mut events,
    );
    capture_changes(
        &options.captured_codes(),
        &mut keys,
        |_| false,
        20,
        &mut events,
    );
    assert_eq!(events.len(), 2);
    assert!(matches!(events[0].kind, EventKind::Key(119, true)));
    assert!(matches!(events[1].kind, EventKind::Key(119, false)));
}
#[test]
fn patterns_compile_chords_with_delays_and_reject_invalid_sequences() {
    let patterns = vec![
        KeyPattern {
            keys: vec![65, 162, 66],
            delay_ms: 25,
            hold_ms: 50,
            ..Default::default()
        },
        KeyPattern {
            keys: vec![67],
            delay_ms: 100,
            hold_ms: 10,
            ..Default::default()
        },
    ];
    let events = pattern_events(&patterns).unwrap();
    let actual: Vec<_> = events
        .iter()
        .map(|e| match e.kind {
            EventKind::Key(k, down) => (e.ms, k, down),
            _ => panic!("expected key"),
        })
        .collect();
    assert_eq!(
        actual,
        vec![
            (25, 162, true),
            (25, 65, true),
            (25, 66, true),
            (75, 66, false),
            (75, 65, false),
            (75, 162, false),
            (175, 67, true),
            (185, 67, false)
        ]
    );
    let state = Automation::default();
    state.set_key_patterns(&patterns).unwrap();
    assert_eq!(state.status().events, 8);
    let repeated = pattern_events(&[KeyPattern {
        keys: vec![162, 65, 65],
        delay_ms: 0,
        hold_ms: 10,
        ..Default::default()
    }])
    .unwrap();
    let sent: Vec<_> = repeated
        .iter()
        .map(|e| match e.kind {
            EventKind::Key(k, down) => (e.ms, k, down),
            _ => panic!("expected key"),
        })
        .collect();
    assert_eq!(
        sent,
        vec![
            (0, 162, true),
            (0, 65, true),
            (10, 65, false),
            (10, 162, false),
            (10, 162, true),
            (10, 65, true),
            (20, 65, false),
            (20, 162, false)
        ]
    );
    assert!(
        state
            .set_key_patterns(&[KeyPattern {
                keys: vec![65],
                delay_ms: 60_001,
                hold_ms: 1,
                ..Default::default()
            }])
            .is_err()
    );
    assert!(
        state
            .set_key_patterns(&[KeyPattern {
                keys: vec![65],
                delay_ms: 0,
                hold_ms: 0,
                ..Default::default()
            }])
            .is_err()
    );
    assert_eq!(
        state.status().events,
        8,
        "invalid edits must not overwrite the macro"
    );
    state.mode.store(3, Ordering::Release);
    assert!(state.set_key_patterns(&patterns).is_err());
    assert_eq!(state.status().events, 8);
}
#[test]
fn hold_first_key_while_playing_individually_timed_steps_and_release_on_stop() {
    let pattern = KeyPattern {
        keys: vec![65, 66, 67],
        delay_ms: 10,
        hold_ms: 100,
        hold_first: true,
        steps: vec![
            KeyStep {
                delay_ms: 5,
                hold_ms: 10,
            },
            KeyStep {
                delay_ms: 20,
                hold_ms: 30,
            },
            KeyStep {
                delay_ms: 40,
                hold_ms: 50,
            },
        ],
    };
    let events = pattern_events(&[pattern.clone()]).unwrap();
    let actual: Vec<_> = events
        .iter()
        .map(|e| match e.kind {
            EventKind::Key(k, down) => (e.ms, k, down),
            _ => panic!("expected key"),
        })
        .collect();
    assert_eq!(
        actual,
        vec![
            (15, 65, true),
            (35, 66, true),
            (65, 66, false),
            (105, 67, true),
            (155, 67, false),
            (155, 65, false)
        ]
    );
    let encoded = serde_json::to_vec(&pattern).unwrap();
    let decoded: KeyPattern = serde_json::from_slice(&encoded).unwrap();
    assert!(decoded.hold_first);
    assert_eq!(decoded.steps.len(), 3);
    let old: KeyPattern = serde_json::from_str(r#"{"keys":[65],"delayMs":0,"holdMs":1}"#).unwrap();
    assert!(!old.hold_first);
    assert!(old.steps.is_empty());
    let mut invalid = pattern.clone();
    invalid.keys.push(65);
    assert!(pattern_events(&[invalid]).is_err());
    let state = Arc::new(Automation::default());
    let worker_state = Arc::clone(&state);
    let sent = Arc::new(Mutex::new(Vec::new()));
    let worker_sent = Arc::clone(&sent);
    let worker = std::thread::spawn(move || {
        let mut events = pattern_events(&[pattern]).unwrap();
        for event in &mut events {
            event.ms *= 100;
        }
        worker_state
            .replay_events(
                &events,
                |k, down| worker_sent.lock().unwrap().push((k, down)),
                |_, _| Ok(()),
                |_, _| {},
            )
            .unwrap();
    });
    let deadline = Instant::now() + Duration::from_secs(3);
    while sent.lock().unwrap().is_empty() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(!sent.lock().unwrap().is_empty());
    state.stop();
    worker.join().unwrap();
    let sent = sent.lock().unwrap();
    assert_eq!(sent.first(), Some(&(65, true)));
    assert!(sent.contains(&(65, false)));
}
#[test]
fn imports_legacy_keyboard_patterns_without_accepting_mouse_events() {
    let source = pattern_events(&[KeyPattern {
        keys: vec![162, 65, 65],
        delay_ms: 10,
        hold_ms: 20,
        ..Default::default()
    }])
    .unwrap();
    let data = serde_json::to_vec(&source).unwrap();
    let restored = Automation::patterns_from_legacy_json(&data).unwrap();
    assert_eq!(restored.len(), 2);
    assert_eq!(restored[0].keys, vec![162, 65]);
    assert_eq!(restored[1].keys, vec![162, 65]);
    assert!(
        Automation::patterns_from_legacy_json(br#"[{"ms":0,"kind":{"Mouse":[1,true]}}]"#).is_err()
    );
}

#[test]
fn pattern_playback_preserves_key_overlap_delay_and_releases_on_stop() {
    let state = Automation::default();
    let sequence = pattern_events(&[
        KeyPattern {
            keys: vec![65, 162],
            delay_ms: 0,
            hold_ms: 25,
            ..Default::default()
        },
        KeyPattern {
            keys: vec![66],
            delay_ms: 30,
            hold_ms: 1,
            ..Default::default()
        },
    ])
    .unwrap();
    let start = Instant::now();
    let mut sent = Vec::new();
    state
        .replay_events(
            &sequence,
            |key, down| sent.push((key, down, start.elapsed())),
            |_, _| Ok(()),
            |_, _| {},
        )
        .unwrap();
    assert_eq!(
        sent.iter()
            .map(|&(key, down, _)| (key, down))
            .collect::<Vec<_>>(),
        vec![
            (162, true),
            (65, true),
            (65, false),
            (162, false),
            (66, true),
            (66, false)
        ]
    );
    assert!(sent[2].2 >= Duration::from_millis(25));
    assert!(sent[4].2 >= Duration::from_millis(55));
    let state = Arc::new(Automation::default());
    let worker_state = Arc::clone(&state);
    let calls = Arc::new(Mutex::new(Vec::new()));
    let worker_calls = Arc::clone(&calls);
    let worker = std::thread::spawn(move || {
        let events = pattern_events(&[KeyPattern {
            keys: vec![162, 65],
            delay_ms: 0,
            hold_ms: 60_000,
            ..Default::default()
        }])
        .unwrap();
        worker_state
            .replay_events(
                &events,
                |key, down| worker_calls.lock().unwrap().push((key, down)),
                |_, _| Ok(()),
                |_, _| {},
            )
            .unwrap();
    });
    let deadline = Instant::now() + Duration::from_secs(2);
    while calls.lock().unwrap().len() < 2 && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(1));
    }
    state.stop();
    worker.join().unwrap();
    let calls = calls.lock().unwrap();
    assert!(calls.contains(&(162, false)) && calls.contains(&(65, false)));
}

#[test]
fn pattern_shortcut_can_be_cancelled_without_replacing_the_current_macro() {
    let state = Arc::new(Automation::default());
    let original = KeyPattern {
        keys: vec![65],
        delay_ms: 0,
        hold_ms: 10,
        ..Default::default()
    };
    state.set_key_patterns(&[original]).unwrap();
    let revision = state.status().revision;
    let pattern = KeyPattern {
        keys: vec![66],
        delay_ms: 60_000,
        hold_ms: 10,
        ..Default::default()
    };
    state.start_pattern_shortcut(&pattern, vec![]).unwrap();
    assert_eq!(state.status().mode, "playing");
    assert!(state.start_pattern_shortcut(&pattern, vec![]).is_err());
    state.stop();
    let deadline = Instant::now() + Duration::from_secs(2);
    while state.status().mode != "idle" && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(state.status().mode, "idle");
    assert_eq!(state.status().revision, revision);
    assert_eq!(state.status().events, 2);
    assert!(state.contains_any_key(&[65]).unwrap());
    assert!(!state.contains_any_key(&[66]).unwrap());
}
#[test]
fn recorder_orders_simultaneous_modifier_chords() {
    let options = RecordingOptions {
        keys: vec![65, 162],
        mouse_left: false,
        mouse_right: false,
        mouse_middle: false,
        mouse_move: false,
    };
    let mut keys = [false; 256];
    let mut events = Vec::new();
    capture_changes(
        &options.captured_codes(),
        &mut keys,
        |code| code == 65 || code == 162,
        10,
        &mut events,
    );
    capture_changes(
        &options.captured_codes(),
        &mut keys,
        |_| false,
        20,
        &mut events,
    );
    assert!(matches!(events[0].kind, EventKind::Key(162, true)));
    assert!(matches!(events[1].kind, EventKind::Key(65, true)));
    assert!(matches!(events[2].kind, EventKind::Key(65, false)));
    assert!(matches!(events[3].kind, EventKind::Key(162, false)));
}
#[test]
fn macro_files_round_trip_and_reject_invalid_input() {
    let path = std::env::temp_dir().join(format!(
        "kutils-macro-{}-{}.json",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let state = Automation::default();
    state.events.lock().unwrap().push(Event {
        ms: 0,
        kind: EventKind::Key(65, true),
    });
    state.events.lock().unwrap().push(Event {
        ms: 20,
        kind: EventKind::Key(65, false),
    });
    state.save(path.to_str().unwrap()).unwrap();
    assert!(state.save(path.to_str().unwrap()).is_err());
    state.clear().unwrap();
    state.load(path.to_str().unwrap()).unwrap();
    assert_eq!(state.status().events, 2);
    std::fs::write(
        &path,
        br#"[{"ms":20,"kind":{"Key":[65,true]}},{"ms":10,"kind":{"Key":[65,false]}}]"#,
    )
    .unwrap();
    assert!(state.load(path.to_str().unwrap()).is_err());
    std::fs::write(
        &path,
        br#"[{"ms":0,"kind":{"Mouse":[4,true]}},{"ms":10,"kind":{"Mouse":[4,false]}}]"#,
    )
    .unwrap();
    state.load(path.to_str().unwrap()).unwrap();
    assert_eq!(state.status().events, 2);
    std::fs::write(
        &path,
        br#"[{"ms":0,"kind":{"Key":[119,true]}},{"ms":10,"kind":{"Key":[119,false]}}]"#,
    )
    .unwrap();
    state.load(path.to_str().unwrap()).unwrap();
    assert_eq!(state.status().events, 2);
    std::fs::remove_file(path).unwrap();
}
#[test]
fn clicker_completes_stops_and_reports_input_errors() {
    let state = Arc::new(Automation::default());
    let clicks = Arc::new(AtomicU64::new(0));
    let called = Arc::clone(&clicks);
    state
        .start_clicker_using(50, 3, "right", Duration::ZERO, move |right| {
            assert!(right);
            called.fetch_add(1, Ordering::SeqCst);
            Ok(())
        })
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(3);
    while state.status().mode != "idle" && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(state.status().mode, "idle");
    assert_eq!(state.status().completed, 3);
    assert_eq!(clicks.load(Ordering::SeqCst), 3);
    let called = Arc::clone(&clicks);
    state
        .start_clicker_using(50, 100, "left", Duration::ZERO, move |_| {
            called.fetch_add(1, Ordering::SeqCst);
            Ok(())
        })
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(2);
    while state.status().completed == 0 && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(5));
    }
    state.stop();
    let deadline = Instant::now() + Duration::from_secs(2);
    while state.status().mode != "idle" && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(state.status().mode, "idle");
    assert!(state.status().completed < 100);
    state
        .start_clicker_using(50, 1, "left", Duration::ZERO, |_| {
            Err("input rejected".into())
        })
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(2);
    while state.status().mode != "idle" && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(state.status().completed, 0);
    assert_eq!(state.status().error.as_deref(), Some("input rejected"));
}
#[test]
fn shorter_intervals_run_faster_and_long_waits_can_be_stopped() {
    fn measure(interval: u64) -> Duration {
        let state = Arc::new(Automation::default());
        let start = Instant::now();
        state
            .start_clicker_using(interval, 20, "left", Duration::ZERO, |_| Ok(()))
            .unwrap();
        let deadline = start + Duration::from_secs(5);
        while state.status().mode != "idle" && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(state.status().completed, 20);
        start.elapsed()
    }
    let fast = measure(1);
    let slow = measure(50);
    eprintln!(
        "20 simulated clicks: 1 ms interval {:?}; 50 ms interval {:?}",
        fast, slow
    );
    assert!(fast < slow / 2, "shorter interval did not improve timing");
    let state = Arc::new(Automation::default());
    state
        .start_clicker_using(60_000, 2, "left", Duration::ZERO, |_| Ok(()))
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(2);
    while state.status().completed == 0 && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(state.status().completed, 1);
    let stop = Instant::now();
    state.stop();
    while state.status().mode != "idle" && stop.elapsed() < Duration::from_secs(2) {
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(state.status().mode, "idle");
    assert!(stop.elapsed() < Duration::from_secs(1));
}
#[test]
fn rejects_unbounded_clicks_and_empty_macro() {
    let a = Arc::new(Automation::default());
    assert!(a.start_clicker(0, 20, "left").is_err());
    assert!(a.start_clicker(100, 0, "left").is_err());
    assert!(a.start_playback(1, 0).is_err());
    assert!(a.start_playback(0, 0).is_err());
    assert_eq!(a.status().mode, "idle");
}

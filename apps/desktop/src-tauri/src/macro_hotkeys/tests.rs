use super::*;
#[test]
fn pattern_shortcuts_validate_individual_bindings_and_collisions() {
    assert!(validate_pattern_playback(1, 0).is_ok());
    assert!(validate_pattern_playback(100, 60_000).is_ok());
    assert!(validate_pattern_playback(0, 0).is_err());
    assert!(validate_pattern_playback(101, 0).is_err());
    assert!(validate_pattern_playback(1, 60_001).is_err());
    let first = PatternBinding {
        shortcut: Shortcut {
            key: 116,
            modifiers: 0, keys: Default::default(), hid: None
        },
        pattern: KeyPattern {
            keys: vec![162, 65],
            delay_ms: 30,
            hold_ms: 100,
            ..Default::default()
        },
    };
    let mut second = first.clone();
    second.shortcut.key = 117;
    second.pattern.keys = vec![66];
    assert!(validate_pattern_bindings(&[first.clone(), second.clone()], &[120, 121, 122]).is_ok());
    second.shortcut = first.shortcut;
    assert!(validate_pattern_bindings(&[first.clone(), second], &[]).is_err());
    assert!(validate_pattern_bindings(&[first.clone()], &[65]).is_err());
    let mut self_trigger = first.clone();
    self_trigger.pattern.keys = vec![116];
    assert!(validate_pattern_bindings(&[self_trigger], &[]).is_err());
    let mut invalid = first;
    invalid.pattern.hold_ms = 0;
    assert!(validate_pattern_bindings(&[invalid], &[]).is_err());
    assert!(validate_pattern_bindings(&[], &[]).is_err());
}
#[test]
fn validates_keys() {
    for key in [33, 38, 45, 46, 96, 105, 106, 107, 109, 110, 111, 124, 135] {
        assert!(Shortcut { key, modifiers: 0, keys: Default::default(), hid: None }.valid(), "key {key}");
    }
    assert!(
        !Shortcut {
            key: 123,
            modifiers: 0, keys: Default::default(), hid: None}
        .valid()
    );
    assert!(
        !Shortcut {
            key: 48,
            modifiers: 0, keys: Default::default(), hid: None}
        .valid()
    );
    assert!(
        Shortcut {
            key: 48,
            modifiers: 2, keys: Default::default(), hid: None}
        .valid()
    );
    assert!(
        !Shortcut {
            key: 186,
            modifiers: 0, keys: Default::default(), hid: None}
        .valid()
    );
    assert!(
        Shortcut {
            key: 186,
            modifiers: 1, keys: Default::default(), hid: None}
        .valid()
    );
    let mut keys = MacroShortcutKeys {
        record: Shortcut {
            key: 120,
            modifiers: 0, keys: Default::default(), hid: None
        },
        play: Shortcut {
            key: 122,
            modifiers: 0, keys: Default::default(), hid: None
        },
    };
    assert!(keys.validate().is_ok());
    keys.play = keys.record;
    assert!(keys.validate().is_err());
    keys.play = Shortcut {
        key: 65,
        modifiers: 0, keys: Default::default(), hid: None
    };
    assert!(keys.validate().is_err());
    keys.play.modifiers = 2;
    assert!(keys.validate().is_ok());
}
#[test]
fn shortcuts_start_and_stop_recording_and_playback_without_sending_input() {
    let keys = MacroShortcutKeys {
        record: Shortcut {
            key: 120,
            modifiers: 0, keys: Default::default(), hid: None
        },
        play: Shortcut {
            key: 122,
            modifiers: 0, keys: Default::default(), hid: None
        },
    };
    let options = RecordingOptions {
        keys: vec![65, 120, 121, 122],
        mouse_left: true,
        mouse_right: false,
        mouse_middle: false,
        mouse_move: false,
    };
    let shared = Arc::new(Mutex::new(Some(MacroShortcutParams {
        options,
        repeats: 1,
        delay_ms: 0,
    })));
    let automation = Arc::new(Automation::default());
    let pattern_reserved = Arc::new(Mutex::new(Vec::new()));
    let wait_idle = |state: &Automation| {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        while state.status().mode != "idle" && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(state.status().mode, "idle");
    };
    dispatch_macro_hotkey(0, keys, &shared, &pattern_reserved, &automation);
    assert_eq!(automation.status().mode, "recording");
    dispatch_macro_hotkey(0, keys, &shared, &pattern_reserved, &automation);
    wait_idle(&automation);
    let file =
        std::env::temp_dir().join(format!("kutilities-shortcuts-{}.json", std::process::id()));
    std::fs::write(&file, br#"[{"ms":10000,"kind":{"Key":[65,false]}}]"#).unwrap();
    automation.load(file.to_str().unwrap()).unwrap();
    {
        let mut current = shared.lock().unwrap();
        let params = current.as_mut().unwrap();
        params.options.keys.clear();
        params.options.mouse_left = false;
        assert!(params.validate().is_ok());
    }
    dispatch_macro_hotkey(0, keys, &shared, &pattern_reserved, &automation);
    assert_eq!(automation.status().mode, "idle");
    assert!(automation.status().error.is_some());
    dispatch_macro_hotkey(1, keys, &shared, &pattern_reserved, &automation);
    assert_eq!(automation.status().mode, "playing");
    dispatch_macro_hotkey(1, keys, &shared, &pattern_reserved, &automation);
    wait_idle(&automation);
    std::fs::write(&file, br#"[{"ms":0,"kind":{"Key":[122,true]}}]"#).unwrap();
    automation.load(file.to_str().unwrap()).unwrap();
    dispatch_macro_hotkey(1, keys, &shared, &pattern_reserved, &automation);
    assert_eq!(automation.status().mode, "idle");
    assert!(automation.status().error.is_some());
    std::fs::remove_file(file).unwrap();
}
#[cfg(windows)]
#[test]
fn pattern_listener_dispatches_and_releases_on_close() {
    if std::env::var_os("KUTILITIES_TEST_GLOBAL_HOTKEY").is_none() {
        return;
    }
    use windows_sys::Win32::UI::WindowsAndMessaging::{PostThreadMessageW, WM_HOTKEY};
    let automation = Arc::new(Automation::default());
    let bindings = vec![PatternBinding {
        shortcut: Shortcut {
            key: 0x86,
            modifiers: 2, keys: Default::default(), hid: None
        },
        pattern: KeyPattern {
            keys: vec![65],
            delay_ms: 60_000,
            hold_ms: 10,
            ..Default::default()
        },
    }];
    let state = MacroHotkeys::default();
    let (id, handle) =
        start_pattern_listener(bindings.clone(), 2, 50, Arc::clone(&automation)).unwrap();
    *state.patterns.lock().unwrap() = Some(PatternListener {
        id,
        bindings,
        handle,
    });
    *state.pattern_reserved.lock().unwrap() = vec![0x86];
    assert_ne!(unsafe { PostThreadMessageW(id, WM_HOTKEY, 1, 0) }, 0);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    while automation.status().mode != "playing" && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert_eq!(automation.status().mode, "playing");
    state.disable_all().unwrap();
    automation.stop();
    while automation.status().mode != "idle" && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert_eq!(automation.status().mode, "idle");
    assert!(state.patterns.lock().unwrap().is_none());
    assert!(state.pattern_reserved.lock().unwrap().is_empty());
}
#[cfg(windows)]
#[test]
fn listener_receives_messages_and_releases() {
    if std::env::var_os("KUTILITIES_TEST_GLOBAL_HOTKEY").is_none() {
        return;
    }
    use windows_sys::Win32::UI::WindowsAndMessaging::{PostThreadMessageW, WM_HOTKEY, WM_QUIT};
    let (tx, rx) = std::sync::mpsc::channel();
    let (id, handle) = start_listener(
        [
            Shortcut {
                key: 0x83,
                modifiers: 2, keys: Default::default(), hid: None
            },
            Shortcut {
                key: 0x85,
                modifiers: 1, keys: Default::default(), hid: None
            },
        ],
        move |index| {
            let _ = tx.send(index);
        },
    )
    .unwrap();
    for index in 1..=2 {
        assert_ne!(unsafe { PostThreadMessageW(id, WM_HOTKEY, index, 0) }, 0);
    }
    let actions: Vec<_> = (0..2)
        .map(|_| rx.recv_timeout(std::time::Duration::from_secs(2)).unwrap())
        .collect();
    let state = MacroHotkeys::default();
    *state.listener.lock().unwrap() = Some(Listener {
        id,
        keys: MacroShortcutKeys {
            record: Shortcut {
                key: 0x83,
                modifiers: 2, keys: Default::default(), hid: None
            },
            play: Shortcut {
                key: 0x85,
                modifiers: 1, keys: Default::default(), hid: None
            },
        },
        handle,
    });
    state.disable().unwrap();
    let (id, handle) = start_listener(
        [
            Shortcut {
                key: 0x83,
                modifiers: 2, keys: Default::default(), hid: None
            },
            Shortcut {
                key: 0x85,
                modifiers: 1, keys: Default::default(), hid: None
            },
        ],
        |_| {},
    )
    .unwrap();
    assert_ne!(unsafe { PostThreadMessageW(id, WM_QUIT, 0, 0) }, 0);
    handle.join().unwrap();
    assert_eq!(actions, vec![0, 1]);
}

#[test]
fn mouse_shortcuts_validate_conflicts_and_are_not_recorded() {
    let keys = MacroShortcutKeys { record: Shortcut {key: 1, modifiers: 0, keys: Default::default(), hid: None}, play: Shortcut {key: 5, modifiers: 2, keys: Default::default(), hid: None} };
    assert!(keys.validate().is_ok());
    assert!(!Shortcut {key: 5, modifiers: 0, keys: Default::default(), hid: None}.valid_keyboard());
    let binding = PatternBinding { shortcut: Shortcut {key: 5, modifiers: 0, keys: Default::default(), hid: None}, pattern: KeyPattern { keys: vec![65], delay_ms: 0, hold_ms: 10, ..Default::default() } };
    assert!(validate_pattern_bindings(&[binding], &keys.as_bytes()).is_err());
    let mut options = RecordingOptions { keys: vec![], mouse_left:true, mouse_right:true, mouse_middle:true, mouse_move:true };
    exclude_mouse_shortcuts(&mut options, keys);
    assert!(!options.mouse_left && options.mouse_right && options.mouse_middle && options.mouse_move);
}
#[cfg(windows)]
#[test]
fn mouse_hook_listener_dispatches_and_can_be_released() {
    if std::env::var_os("KUTILITIES_TEST_MOUSE_HOOK").is_none() { return; }
    use windows_sys::Win32::UI::WindowsAndMessaging::{PostThreadMessageW, WM_QUIT};
    let (tx, rx) = std::sync::mpsc::channel();
    let (id, handle) = start_listener([Shortcut{key:5,modifiers:0, keys: Default::default(), hid: None},Shortcut{key:6,modifiers:2, keys: Default::default(), hid: None}], move |action| { let _ = tx.send(action); }).unwrap();
    assert_ne!(unsafe { PostThreadMessageW(id, mouse_hook::MOUSE_SHORTCUT_MESSAGE, 2, 0) }, 0);
    assert_eq!(rx.recv_timeout(std::time::Duration::from_secs(2)).unwrap(), 1);
    assert_ne!(unsafe { PostThreadMessageW(id, WM_QUIT, 0, 0) }, 0);
    handle.join().unwrap();
}

#[cfg(windows)]
#[test]
fn clicker_rejects_shortcuts_used_by_mouse_and_keyboard_patterns() {
    let state=MacroHotkeys::default();
    let binding=PatternBinding {shortcut:Shortcut{key:5,modifiers:0, keys: Default::default(), hid: None},pattern:KeyPattern{keys:vec![65],delay_ms:0,hold_ms:10,..Default::default()}};
    *state.patterns.lock().unwrap()=Some(PatternListener{id:0,bindings:vec![binding],handle:std::thread::spawn(||{})});
    assert!(state.validate_clicker_shortcut(Shortcut{key:5,modifiers:2, keys: Default::default(), hid: None}).is_err());
    assert!(state.validate_clicker_shortcut(Shortcut{key:65,modifiers:2, keys: Default::default(), hid: None}).is_err());
    assert!(state.validate_clicker_shortcut(Shortcut{key:6,modifiers:0, keys: Default::default(), hid: None}).is_ok());
    state.patterns.lock().unwrap().take().unwrap().handle.join().unwrap();
    let keys=MacroShortcutKeys{record:Shortcut{key:5,modifiers:0, keys: Default::default(), hid: None},play:Shortcut{key:120,modifiers:0, keys: Default::default(), hid: None}};
    *state.listener.lock().unwrap()=Some(Listener{id:0,keys,handle:std::thread::spawn(||{})});
    assert!(state.validate_clicker_shortcut(Shortcut{key:5,modifiers:0, keys: Default::default(), hid: None}).is_err());
    assert!(state.validate_clicker_shortcut(Shortcut{key:6,modifiers:0, keys: Default::default(), hid: None}).is_ok());
    state.listener.lock().unwrap().take().unwrap().handle.join().unwrap();
}

#[test]
fn chords_roundtrip_and_legacy_shortcuts_remain_valid() {
    let chord: Shortcut = serde_json::from_str(r#"{"key":65,"modifiers":2,"keys":[17,5,65]}"#).unwrap();
    assert!(chord.valid());
    assert_eq!(chord.codes(),vec![5,17,65]);
    let restored: Shortcut=serde_json::from_slice(&serde_json::to_vec(&chord).unwrap()).unwrap();
    assert_eq!(chord,restored);
    let old: Shortcut=serde_json::from_str(r#"{"key":65,"modifiers":2}"#).unwrap();
    assert_eq!(old.codes(),vec![17,65]);
    assert!(old.conflicts(chord));
    assert!(serde_json::from_str::<Shortcut>(r#"{"key":65,"modifiers":0,"keys":[65,65]}"#).is_err());
}

#[test]
fn wheel_and_dynamic_virtual_keys_roundtrip() {
    let s:Shortcut=serde_json::from_str(r#"{"key":256,"modifiers":0,"keys":[162,256]}"#).unwrap();
    assert!(s.valid());assert_eq!(s.codes(),vec![162,256]);
    assert_eq!(serde_json::from_slice::<Shortcut>(&serde_json::to_vec(&s).unwrap()).unwrap(),s);
    let opposite:Shortcut=serde_json::from_str(r#"{"key":257,"modifiers":0,"keys":[256,257]}"#).unwrap();
    assert!(!opposite.valid());
    let media:Shortcut=serde_json::from_str(r#"{"key":179,"modifiers":0,"keys":[179]}"#).unwrap();assert!(media.valid());
}

#[test]
fn generic_and_specific_modifiers_detect_overlapping_shortcuts() {
    let generic:Shortcut=serde_json::from_str(r#"{"key":17,"modifiers":0,"keys":[17]}"#).unwrap();
    let left:Shortcut=serde_json::from_str(r#"{"key":162,"modifiers":0,"keys":[162]}"#).unwrap();
    let right:Shortcut=serde_json::from_str(r#"{"key":163,"modifiers":0,"keys":[163]}"#).unwrap();
    assert!(generic.conflicts(left));assert!(generic.conflicts(right));assert!(!left.conflicts(right));
    assert!(left.reserved_codes().is_empty());
}

#[test]
fn raw_hid_shortcuts_roundtrip_and_detect_conflicts(){
 let json=r#"{"key":0,"modifiers":0,"keys":[],"hid":{"vendorId":4660,"productId":22136,"collectionPage":65280,"collectionUsage":1,"usagePage":9,"usage":4}}"#;
 let s:Shortcut=serde_json::from_str(json).unwrap();assert!(s.valid());assert!(s.conflicts(s));
 let restored:Shortcut=serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();assert_eq!(restored,s);
 let invalid=json.replace("\"usage\":4","\"usage\":0");assert!(!serde_json::from_str::<Shortcut>(&invalid).unwrap().valid());
}

#[cfg(windows)]
#[test]
fn raw_hid_event_dispatches_once_per_press(){
 if std::env::var_os("KUTILITIES_TEST_RAW_HID").is_none(){return;}
 use windows_sys::Win32::UI::WindowsAndMessaging::{PeekMessageW,MSG,PM_NOREMOVE,PM_REMOVE};
 let s:Shortcut=serde_json::from_str(r#"{"key":0,"modifiers":0,"keys":[],"hid":{"vendorId":1,"productId":2,"collectionPage":65280,"collectionUsage":1,"usagePage":9,"usage":4}}"#).unwrap();
 let mut msg=MSG::default();unsafe{PeekMessageW(&mut msg,std::ptr::null_mut(),0,0,PM_NOREMOVE);}
 let _hook=mouse_hook::MouseHook::install(&[s]).unwrap();let button=s.hid.unwrap();
 let down=raw_hid::HidEvent{button,down:true};let up=raw_hid::HidEvent{button,down:false};
 mouse_hook::handle_hid(down);
 assert_ne!(unsafe{PeekMessageW(&mut msg,std::ptr::null_mut(),mouse_hook::MOUSE_SHORTCUT_MESSAGE,mouse_hook::MOUSE_SHORTCUT_MESSAGE,PM_REMOVE)},0);
 mouse_hook::handle_hid(down);assert_eq!(unsafe{PeekMessageW(&mut msg,std::ptr::null_mut(),mouse_hook::MOUSE_SHORTCUT_MESSAGE,mouse_hook::MOUSE_SHORTCUT_MESSAGE,PM_REMOVE)},0);
 mouse_hook::handle_hid(up);mouse_hook::handle_hid(down);
 assert_ne!(unsafe{PeekMessageW(&mut msg,std::ptr::null_mut(),mouse_hook::MOUSE_SHORTCUT_MESSAGE,mouse_hook::MOUSE_SHORTCUT_MESSAGE,PM_REMOVE)},0);
}

#[test]
fn raw_keyboard_identity_conflicts_with_the_same_generic_shortcut(){
 let raw:Shortcut=serde_json::from_str(r#"{"key":0,"modifiers":0,"keys":[],"hid":{"vendorId":0,"productId":0,"collectionPage":1,"collectionUsage":6,"usagePage":7,"usage":30,"deviceId":101,"virtualKey":65}}"#).unwrap();
 let generic:Shortcut=serde_json::from_str(r#"{"key":65,"modifiers":0,"keys":[65]}"#).unwrap();
 let other:Shortcut=serde_json::from_str(r#"{"key":0,"modifiers":0,"keys":[],"hid":{"vendorId":0,"productId":0,"collectionPage":1,"collectionUsage":6,"usagePage":7,"usage":30,"deviceId":102,"virtualKey":65}}"#).unwrap();
 assert!(raw.valid());assert!(raw.conflicts(generic));assert!(!raw.conflicts(other));
 let restored:Shortcut=serde_json::from_slice(&serde_json::to_vec(&raw).unwrap()).unwrap();assert_eq!(raw,restored);
}

use super::*;

#[test]
fn resident_kit_browser_metadata_confirm_ack_and_cancel_keep_target_identity() {
    if crate::native_library::process::isolated() {
        return;
    }
    let _library = crate::native_library::load().unwrap();
    let (mut app, (mut editor, mut receiver)) = app("resident kit");
    let open = Open::Kit {
        track: 1,
        layer: Some(9),
        song: 2,
        request: 3,
    };
    request(&mut app, &mut editor, open);
    assert!(app.drum_browser.open && !app.patch_browser.open);
    assert!(app.drum_browser.focus_window);
    let candidate = crate::drum_browser::tests::candidate("kit");
    app.plugins = vec![plugin("kit", crate::plugin_list::PluginKind::Instrument)];
    app.resident.as_mut().unwrap().preparation_target = Some(open);
    app.drum_browser.kits = vec![candidate.clone()];
    app.drum_browser.results = vec![0];
    app.drum_browser.selected = Some(0);
    app.patch_browser.requests.applied = Some(candidate.clone());
    app.drum_browser.prepared = Some(crate::patch_preparation::Prepared {
        candidate,
        state: vec![1, 2, 3],
    });
    let ctx = egui::Context::default();
    app.drum_browser.editing = Some(app.drum_browser.saved.query.clone());
    let mut ime = vec![egui::Event::Ime(egui::ImeEvent::Preedit {
        text: "あ".into(),
        active_range_chars: None,
    })];
    ime.extend(drum_keys(egui::Key::Enter));
    drum_frame(&mut app, &ctx, ime);
    assert!(app.drum_browser.editing.is_some() && app.drum_browser.open);
    assert!(!app.resident_waiting());
    drum_frame(
        &mut app,
        &ctx,
        vec![egui::Event::Ime(egui::ImeEvent::Preedit {
            text: String::new(),
            active_range_chars: None,
        })],
    );
    drum_frame(&mut app, &ctx, drum_keys(egui::Key::Escape));
    assert!(app.drum_browser.open && app.drum_browser.editing.is_none());
    drum_frame(&mut app, &ctx, drum_keys(egui::Key::Enter));
    assert!(app.resident_waiting());
    let (offered, bytes) = selected(&mut receiver);
    assert_eq!(offered.target, open);
    assert_eq!(bytes, [1, 2, 3]);
    let kit = offered.kit.unwrap();
    assert_eq!(kit.layer, 9);
    assert_eq!(
        kit.notes.iter().map(|n| n.note).collect::<Vec<_>>(),
        [0, 127]
    );
    assert_eq!(kit.notes[0].name, "Original name");
    assert_eq!(kit.notes[1].name, "");
    answer(&mut app, &mut editor, Ok(()));
    assert!(!app.drum_browser.open);
    assert_eq!(
        receiver.receive::<ToEditor>().unwrap(),
        Some(ToEditor::BrowserConfirmed { target: open })
    );
    let next = Open::Kit {
        track: 1,
        layer: Some(9),
        song: 2,
        request: 4,
    };
    request(&mut app, &mut editor, next);
    assert!(app.drum_browser.prepared.is_none());
    assert!(app.patch_browser.requests.applied.is_some());
    app.confirm_resident_kit();
    assert!(app.drum_browser.confirm && app.drum_browser.awaiting.is_some());
    assert!(app.patch_browser.requests.desired.is_some());
    assert!(!app.resident_waiting());
    assert!(app.patch_browser.requests.next().is_some());
    assert!(app.patch_browser.requests.ready().is_some());
    app.patch_browser.requests.finish(false);
    app.drum_browser.prepared = Some(crate::patch_preparation::Prepared {
        candidate: app.drum_browser.kits[0].clone(),
        state: vec![4, 5, 6],
    });
    app.drum_patch_finished(false);
    assert!(app.drum_browser.prepared.is_none() && !app.drum_browser.confirm);
    assert!(app.drum_browser.awaiting.is_none());
    assert!(!app.resident_waiting());
    drum_frame(&mut app, &ctx, drum_keys(egui::Key::Escape));
    assert_eq!(
        receiver.receive::<ToEditor>().unwrap(),
        Some(ToEditor::KitClosed { target: next })
    );
    assert!(!app.resident_waiting());
}

pub(super) fn drum_keys(key: egui::Key) -> Vec<egui::Event> {
    [true, false]
        .into_iter()
        .map(|pressed| egui::Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        })
        .collect()
}

#[test]
fn node_kit_applies_on_load_and_both_keys_close() {
    if crate::native_library::process::isolated() {
        return;
    }
    use crate::drum_browser::{identity, Focus};
    use crate::resident_ipc::NodePreset;
    let _library = crate::native_library::load().unwrap();
    let (mut app, (mut editor, mut receiver)) = app("resident live kit");
    app.plugins = vec![plugin("kit", crate::plugin_list::PluginKind::Instrument)];
    let mut light = crate::drum_browser::tests::candidate("kit");
    light.measurement.drum_kit_notes = None;
    let mut heavy = light.clone();
    heavy.path = "X:/kits/heavy.sfz".into();
    heavy.measurement.sfz_sample_bytes = Some(64_000_000);
    let mut previous = light.clone();
    previous.display = "Old kit".into();
    previous.path = "X:/kits/old.sfz".into();
    app.drum_browser.saved.selected = Some(identity(&previous));
    app.drum_browser.saved.query = previous.display.clone();
    app.drum_browser.saved.focus = Focus::Notes;
    let ctx = egui::Context::default();
    for (request, key) in [(1, egui::Key::Enter), (2, egui::Key::Escape)] {
        let (kit, index) = if request == 1 {
            (&heavy, 1)
        } else {
            (&light, 0)
        };
        let node = NodeBrowser {
            request,
            master: false,
            plugin: crate::config::PluginKey::from_plugin(&app.plugins[0]),
            event_input: true,
            drum_track: Some(3),
            preset: Some(NodePreset {
                label: kit.display.clone(),
                path: Some(kit.path.to_str().unwrap().into()),
                value: None,
            }),
        };
        let target = node.kit_target().unwrap();
        editor.send(&ToPlayer::OpenNode(node)).unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        while shown(&app) != Some(target) {
            assert!(!app.poll_resident());
            assert!(Instant::now() < deadline);
            std::thread::yield_now();
        }
        assert!(app.live_resident_kit());
        if request == 1 {
            assert!(app.drum_browser.selected().is_none());
            app.patch_catalog.replace(
                vec![light.clone(), heavy.clone(), previous.clone()],
                &app.plugins,
            );
            app.sync_drum_catalog();
        }
        assert_eq!(app.drum_browser.selected, Some(index));
        assert!(app.drum_browser.results.contains(&index));
        assert!(app.drum_browser.saved.query.is_empty());
        assert_eq!(app.drum_browser.saved.focus, Focus::Kits);
        assert!(app.patch_browser.requests.desired.is_none());
        app.select_drum_kit(0);
        send_live_kit(&mut app, &ctx, &mut receiver, target);
        answer(&mut app, &mut editor, Ok(()));
        assert!(app.drum_browser.open);
        assert!(!app.drum_browser.audition_started);
        assert!(app.patch_browser.requests.applied.is_some());

        app.select_drum_kit(1);
        assert!(app.patch_browser.requests.desired.is_none());
        drum_frame(&mut app, &ctx, drum_keys(egui::Key::Space));
        send_live_kit(&mut app, &ctx, &mut receiver, target);
        answer(&mut app, &mut editor, Err("could not apply".into()));
        assert_eq!(
            app.patch_browser.requests.applied.as_ref().unwrap().path,
            app.drum_browser.kits[0].path
        );
        drum_frame(&mut app, &ctx, drum_keys(egui::Key::Space));
        send_live_kit(&mut app, &ctx, &mut receiver, target);
        answer(&mut app, &mut editor, Ok(()));
        assert_eq!(
            app.patch_browser.requests.applied.as_ref().unwrap().path,
            app.drum_browser.kits[1].path
        );
        drum_frame(&mut app, &ctx, drum_keys(key));
        assert!(!app.drum_browser.open);
        assert_eq!(
            receiver.receive::<ToEditor>().unwrap(),
            Some(ToEditor::BrowserClosed { target })
        );
    }
}

fn send_live_kit(app: &mut App, ctx: &egui::Context, receiver: &mut Receiver, target: Open) {
    let ticket = app.patch_browser.requests.next().unwrap();
    app.remember_preparation_target();
    app.patch_browser
        .preparation
        .start_with(ticket.candidate, ctx.clone(), |_| Ok(vec![1, 2, 3]));
    settle(app, ctx);
    let (offer, bytes) = selected(receiver);
    assert_eq!(offer.target, target);
    assert_eq!(bytes, [1, 2, 3]);
    assert!(app.drum_browser.prepared.is_none());
    assert!(!app.drum_browser.audition_started);
}

pub(super) fn drum_frame(app: &mut App, ctx: &egui::Context, events: Vec<egui::Event>) {
    let _ = crate::egui_frame::headless(ctx.run_ui(
        egui::RawInput {
            events,
            ..Default::default()
        },
        |ui| app.draw_drum_browser(ui),
    ));
}

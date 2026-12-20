//! Real installed patches chosen one after another all reach an answering editor.
use super::*;

/// One GUI frame as `App::update` runs it, minus what needs a real window.
fn tick(app: &mut App, ctx: &egui::Context, events: Vec<egui::Event>) {
    assert!(!app.poll_resident(), "link closed early");
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1100.0, 750.0),
        )),
        events,
        ..Default::default()
    };
    let _ = crate::egui_frame::headless(ctx.run_pass(input, |ctx| {
        app.host.pump();
        app.handle_events();
        app.initialize_favorites();
        app.poll_effect_preparation();
        if let Some(notice) = app
            .effect_catalog
            .update(!app.scanning && !app.deferred_scan && !app.restoring, ctx)
        {
            app.status = notice;
        }
        app.poll_patch_catalog(ctx);
        app.poll_catalog_startup(ctx);
        app.poll_browser_load();
        app.browser_ui(ctx);
        app.poll_browser_patch(ctx);
        app.poll_effect_browser(ctx);
        app.effect_browser_ui(ctx);
    }));
}

fn key(key: egui::Key) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Default::default(),
    }
}

/// An editor that applies every selection after `delay`, as the real one does.
fn answering_editor(
    editor: std::sync::Arc<std::sync::Mutex<Sender>>,
    mut editor_in: Receiver,
    delay: Duration,
) -> std::sync::Arc<std::sync::Mutex<Vec<String>>> {
    let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let record = seen.clone();
    std::thread::spawn(move || {
        while let Ok(Some(ToEditor::Selected(selected))) = editor_in.receive::<ToEditor>() {
            resident_ipc::read_state(&selected.state).unwrap();
            record
                .lock()
                .unwrap()
                .push(selected.preset_name.unwrap_or_default());
            std::thread::sleep(delay);
            if editor
                .lock()
                .unwrap()
                .send(&ToPlayer::Applied(Ok(())))
                .is_err()
            {
                return;
            }
        }
    });
    seen
}

fn settled(app: &App) -> bool {
    let requests = &app.patch_browser.requests;
    requests.selected.as_ref().is_some_and(|selected| {
        requests.applied.as_ref().is_some_and(|applied| {
            crate::patch_browser_requests::same(&selected.candidate, applied)
        })
    })
}

#[test]
#[ignore = "needs the installed plugins and patch catalog"]
fn real_patch_choices_each_reach_the_editor() {
    let _library = crate::native_library::load().unwrap();
    let (mut app, (mut editor, editor_in)) = app("resident real patches");
    // The installed plugins come from the user's cache; saves stay in the test directory.
    let scratch = std::mem::replace(
        &mut app.config_path,
        App::prepare_mode(true).config_path.clone(),
    );
    app.load_plugin_cache();
    app.config_path = scratch;
    assert!(!app.plugins.is_empty(), "no plugin cache");
    let ctx = egui::Context::default();
    request(&mut app, &mut editor, Open::Patch { track: 1 });
    let editor = std::sync::Arc::new(std::sync::Mutex::new(editor));
    let seen = answering_editor(editor.clone(), editor_in, Duration::from_millis(600));
    let deadline = Instant::now() + Duration::from_secs(30);
    while app.patch_browser.results.is_empty() {
        assert!(
            Instant::now() < deadline,
            "no patches listed: {}",
            app.status
        );
        tick(&mut app, &ctx, Vec::new());
        std::thread::sleep(Duration::from_millis(5));
    }
    let presets = app.patch_browser.snapshot.as_ref().unwrap().presets[0].len();
    for round in 0..8u64 {
        match round % 3 {
            0 => tick(&mut app, &ctx, vec![key(egui::Key::R)]),
            // A Preset row clicked in the left pane.
            1 => {
                app.patch_browser.preset = 1 + (round as usize * 7) % (presets - 1);
                app.patch_browser.filter(true);
                tick(&mut app, &ctx, Vec::new());
            }
            // The editor's patch button pressed again.
            _ => {
                let open = Open::Patch { track: 1 };
                editor.lock().unwrap().send(&ToPlayer::Open(open)).unwrap();
                tick(&mut app, &ctx, Vec::new());
            }
        }
        let until = Instant::now() + Duration::from_millis(150 + round * 120);
        while Instant::now() < until {
            tick(&mut app, &ctx, Vec::new());
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    let deadline = Instant::now() + Duration::from_secs(30);
    while !settled(&app) {
        assert!(
            Instant::now() < deadline,
            "last choice never applied; status={:?} sent={:?} selected={:?} preparing={} applying={} waiting={}",
            app.status,
            seen.lock().unwrap(),
            app.patch_browser
                .requests
                .selected
                .as_ref()
                .map(|t| &t.candidate.display),
            app.patch_browser.requests.preparing.is_some(),
            app.patch_browser.requests.applying.is_some(),
            app.resident_waiting(),
        );
        tick(&mut app, &ctx, Vec::new());
        std::thread::sleep(Duration::from_millis(5));
    }
}

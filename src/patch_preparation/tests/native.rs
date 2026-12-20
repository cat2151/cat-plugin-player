//! Real shim/chain acceptance with narrowly injected transaction failures.
use super::*;
use crate::{
    SequencePattern, config::PluginKey, patch_apply::Operation, plugin_list::PluginKind,
    state_store,
};
use std::path::{Path, PathBuf};

mod altitude;
mod browser;
mod editor;
mod favorite_mml;
mod latency;
mod preparation_gate;
mod preset_names;
mod real_jc303;
mod real_surge;
mod retained_latency;
mod retention;
mod route;
mod zebralette3;

fn key(mode: &str) -> PluginKey {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target/shim/Release/clap_state_test_plugin.clap");
    assert!(path.is_file());
    PluginKey {
        format: "CLAP".into(),
        id: format!("cat.test.state.{mode}"),
        name: format!("State {mode}"),
        vendor: "cat test".into(),
        bundle_path: path.to_string_lossy().into_owned(),
    }
}

fn app(path: &Path) -> App {
    let mut app = App::prepare();
    app.config_path = Ok(path.into());
    app.output = None;
    app.restore = None;
    app.restore_effect.clear();
    app.deferred_scan = false;
    app.plugins.clear();
    app.initialize_favorites();
    app
}

fn add(app: &mut App, key: &PluginKey) -> usize {
    let mut plugin = app.host.restore_plugin(key).unwrap();
    plugin.kind = PluginKind::Instrument;
    app.plugins.push(plugin);
    app.plugins.len() - 1
}

fn wait(app: &mut App) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while app.pending.is_some() {
        assert!(Instant::now() < deadline);
        app.host.pump_startup();
        app.handle_events();
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn prepared(key: &PluginKey, bytes: &[u8]) -> Prepared {
    let mut candidate = candidate();
    candidate.plugin_id.clone_from(&key.id);
    candidate.plugin_name.clone_from(&key.name);
    Prepared {
        candidate,
        state: bytes.into(),
    }
}

fn files(root: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    fn read(root: &Path, out: &mut Vec<(PathBuf, Vec<u8>)>) {
        if !root.is_dir() {
            return;
        }
        for item in std::fs::read_dir(root).unwrap() {
            let path = item.unwrap().path();
            if path.is_dir() {
                read(&path, out);
            } else {
                out.push((path.clone(), std::fs::read(&path).unwrap()));
            }
        }
    }
    let mut result = Vec::new();
    read(root, &mut result);
    result.sort_by(|a, b| a.0.cmp(&b.0));
    result
}

#[test]
#[ignore = "requires compiled CLAP fixture and S06_NATIVE_WORK_DIR"]
fn native_patch_transaction_boundaries_and_preservation() {
    let _library = crate::native_library::load().unwrap();
    transaction_cases();
    native_preparation_busy_actions_and_applied_save_failure();
    native_rollback_recovery();
}

fn transaction_cases() {
    let root = PathBuf::from(std::env::var_os("S06_NATIVE_WORK_DIR").unwrap());
    let normal = key("normal");
    let other = key("context");
    for (case, target, failure, bytes, stopped) in [
        ("backup", &normal, vec![Operation::Backup], vec![5], false),
        ("native-load", &normal, vec![], vec![0], true),
        (
            "current-chain",
            &normal,
            vec![Operation::Chain],
            vec![5],
            false,
        ),
        (
            "rollback",
            &normal,
            vec![Operation::Chain, Operation::Rollback],
            vec![5],
            true,
        ),
        (
            "resume",
            &normal,
            vec![Operation::Apply, Operation::Resume],
            vec![5],
            false,
        ),
        ("creation", &other, vec![Operation::Create], vec![5], true),
        ("replacement-load", &other, vec![], vec![0], false),
        (
            "replacement-chain",
            &other,
            vec![Operation::Chain],
            vec![5],
            true,
        ),
        ("current-success", &normal, vec![], vec![5], true),
        ("replacement-success", &other, vec![], vec![5], false),
        ("replacement-stopped-success", &other, vec![], vec![5], true),
        ("current-playing-success", &normal, vec![], vec![5], false),
    ] {
        let path = root.join("browser").join(case).join("config.toml");
        let mut app = app(&path);
        let index = add(&mut app, &normal);
        add(&mut app, &other);
        app.load_plugin(index);
        wait(&mut app);
        let id = app.instrument_id().unwrap();
        app.instances
            .iter_mut()
            .find(|i| i.id == id)
            .unwrap()
            .preset_name = Some("Previous patch".into());
        app.host.load_state(id, &[4]).unwrap();
        let effect = add(&mut app, &key("effect"));
        app.plugins[effect].kind = PluginKind::Effect;
        app.load_plugin(effect);
        wait(&mut app);
        let effects = app.effect_ids();
        assert_eq!(effects.len(), 1);
        let bypass = stopped;
        app.effect_bypassed = bypass;
        app.sequence_pattern = if stopped {
            SequencePattern::Off
        } else {
            SequencePattern::Steps
        };
        app.selected_sequence = SequencePattern::GuitarArpeggio;
        app.sequence_velocity = crate::SequenceVelocity::Range40To100;
        app.sequence_modulation = Some(crate::SequenceModulation::Sweep);
        let velocity = app.sequence_velocity;
        let modulation = app.sequence_modulation;
        app.favorites.active = vec![
            (id, "instrument-selection".into()),
            (effects[0], "effect-selection".into()),
        ];
        app.save_plugin_state(id).unwrap();
        app.save_plugin_state(effects[0]).unwrap();
        app.save_session();
        let before = files(path.parent().unwrap());
        let pattern = app.sequence_pattern;
        let favorites = app.favorites.active.clone();
        app.patch_failures = failure;
        // Target lookup must select an instrument identity even when the same
        // CLAP ID is also used as an effect in the connected chain.
        let prepared = prepared(target, &bytes);
        app.patch_browser
            .requests
            .select(prepared.candidate.clone(), 1);
        app.patch_browser.requests.next().unwrap();
        app.patch_browser.requests.ready().unwrap();
        app.apply_patch(prepared);
        wait(&mut app);
        assert!(app.pending.is_none() && !app.preset_change_busy());
        assert_eq!(app.host.save_state(effects[0]).unwrap(), [1]);
        assert_eq!(app.effect_ids(), effects);
        assert_eq!(app.effect_bypassed, bypass);
        assert_eq!(app.sequence_velocity, velocity);
        assert_eq!(app.sequence_modulation, modulation);
        if case.ends_with("success") {
            assert!(
                app.status.contains("Browse patch:"),
                "{case}: {}",
                app.status
            );
            assert_eq!(
                app.patch_browser
                    .requests
                    .applied
                    .as_ref()
                    .unwrap()
                    .plugin_id,
                target.id
            );
            let current = app.instrument_id().unwrap();
            assert_eq!(app.host.save_state(current).unwrap(), [5]);
            assert_eq!(app.sequence_pattern, pattern);
            assert_eq!(
                app.favorites.active,
                vec![(effects[0], "effect-selection".into())]
            );
            assert_eq!(state_store::load(&path, target).unwrap(), Some(vec![5]));
            if target.id != normal.id {
                assert_eq!(state_store::load(&path, &normal).unwrap(), Some(vec![4]));
                assert_eq!(
                    state_store::load_preset_name(&path, &normal).as_deref(),
                    Some("Previous patch")
                );
            }
        } else {
            assert!(
                app.status.contains("Browse patch failed"),
                "{case}: {}",
                app.status
            );
            assert_eq!(app.instrument_id(), Some(id));
            assert_eq!(app.sequence_pattern, pattern);
            assert_eq!(app.favorites.active, favorites);
            assert_eq!(files(path.parent().unwrap()), before);
            if case == "rollback" {
                assert!(app.status.contains("rollback failed"));
                assert!(app.save_plugin_state(id).is_err());
                app.save_session();
                assert_eq!(files(path.parent().unwrap()), before);
                drop(app);
                assert_eq!(files(path.parent().unwrap()), before);
                continue;
            }
            assert_eq!(app.host.save_state(id).unwrap(), [4]);
            if case == "resume" {
                assert!(app.status.contains("no audio"));
            }
        }
        // Drop cannot overwrite transaction bytes while no audio device is used.
        drop(app);
    }
}

fn native_preparation_busy_actions_and_applied_save_failure() {
    let root = PathBuf::from(std::env::var_os("S06_NATIVE_WORK_DIR").unwrap());
    let path = root.join("busy").join("config.toml");
    let mut app = app(&path);
    let normal = key("normal");
    let index = add(&mut app, &normal);
    app.load_plugin(index);
    wait(&mut app);
    let id = app.instrument_id().unwrap();
    app.save_plugin_state(id).unwrap();
    app.save_session();
    let before = files(path.parent().unwrap());
    let (release, wait_worker) = mpsc::channel();
    app.patch_browser
        .preparation
        .start_with(candidate(), Default::default(), move |_| {
            wait_worker.recv().unwrap();
            Err("delayed failure".into())
        });
    assert!(app.actions_busy());
    app.load_plugin(index);
    app.start_scan(true);
    app.remove_plugin(id);
    app.add_favorite(id);
    app.load_favorite("missing");
    app.set_effect_bypass(true);
    assert!(!app.reorder_effect(1, 2, true));
    assert!(app.pending.is_none() && !app.scanning);
    assert_eq!(app.instrument_id(), Some(id));
    assert_eq!(files(path.parent().unwrap()), before);
    let ctx = egui::Context::default();
    let old = app.sequence_pattern;
    let _ = crate::egui_frame::headless(ctx.run_ui(
        egui::RawInput {
            events: vec![egui::Event::Key {
                key: egui::Key::Space,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            ..Default::default()
        },
        |ui| {
            egui::CentralPanel::default().show(ui, |ui| app.sequence_controls(ui));
        },
    ));
    assert_eq!(app.sequence_pattern, old);
    release.send(()).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    let result = loop {
        if let Some(result) = app.patch_browser.preparation.poll() {
            break result;
        }
        assert!(Instant::now() < deadline);
        std::thread::yield_now();
    };
    assert!(result.err().unwrap().contains("delayed failure"));
    assert!(!app.preset_change_busy());
    // Failed persistence after native commit must retain the applied sound.
    app.config_path = Err("injected saving destination failure".into());
    app.apply_patch(prepared(&normal, &[5]));
    assert!(
        app.status.contains("applied, saving failed"),
        "{}",
        app.status
    );
    assert_eq!(app.host.save_state(id).unwrap(), [5]);
    assert_eq!(files(path.parent().unwrap()), before);
}

fn native_rollback_recovery() {
    let root = PathBuf::from(std::env::var_os("S06_NATIVE_WORK_DIR").unwrap());
    let path = root.join("recovery").join("config.toml");
    let mut app = app(&path);
    let normal = key("normal");
    let index = add(&mut app, &normal);
    app.load_plugin(index);
    wait(&mut app);
    let id = app.instrument_id().unwrap();
    app.patch_failures = vec![Operation::Chain, Operation::Rollback];
    app.apply_patch(prepared(&normal, &[5]));
    assert!(app.unsafe_state.contains(&id));
    app.patch_failures.clear();
    app.load_plugin(index);
    wait(&mut app);
    assert_ne!(app.instrument_id(), Some(id));
    assert!(app.unsafe_state.is_empty());
    app.apply_patch(prepared(&normal, &[6]));
    assert!(app.status.contains("Browse patch:"));
    assert_eq!(state_store::load(&path, &normal).unwrap(), Some(vec![6]));
    // A scan-list change after preparation cannot apply a stale CLAP identity.
    app.plugins[index].format = "VST3".into();
    let previous = app.instrument_id();
    app.apply_patch(prepared(&normal, &[5]));
    assert!(app.status.contains("no longer available"));
    assert_eq!(app.instrument_id(), previous);
}

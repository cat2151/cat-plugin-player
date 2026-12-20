//! Installed Altitude through the real browser worker and patch transaction, without a device.
use super::*;
use crate::{
    patch_catalog::Candidate,
    plugin_specific::altitude::tests::{candidate, installed},
};

const MACROS: &str = "LD Hands Up Inc";
const NO_MACROS: &str = "PD Abduction";

/// The shown macro rows: (number, patch name, value).
pub(super) fn rows(app: &App) -> Vec<(usize, Option<String>, Option<u8>)> {
    let controls = &app.macro_lane.controls;
    (0..crate::sequence_modulation::MACROS)
        .filter(|&i| controls.targets[i].is_some())
        .map(|i| (i + 1, controls.names[i].clone(), controls.macros[i]))
        .collect()
}

/// Selects `candidate` in the browser and returns the milliseconds until its processor is
/// ready and until the first audible block, in blocks paced like the audio device.
pub(super) fn switch(app: &mut App, ctx: &egui::Context, candidate: &Candidate) -> (f64, f64) {
    let start = Instant::now();
    app.patch_browser.open = true;
    app.patch_browser.requests.applied = None;
    app.patch_browser.requests.select(candidate.clone(), 0);
    while app.patch_browser.requests.applied.is_none() || app.preset_change_busy() {
        assert!(
            start.elapsed() < Duration::from_secs(30),
            "browser dispatch timeout: {}",
            app.status
        );
        app.host.pump_startup();
        app.handle_events();
        app.poll_browser_patch(ctx);
        std::thread::sleep(Duration::from_millis(1));
    }
    let ready = start.elapsed();
    let mut heard = None;
    for block in 1..=50 {
        let output = crate::session::headless::render();
        if heard.is_none() && output.iter().any(|s| s.abs() > 1e-4) {
            heard = Some(start.elapsed());
        }
        app.host.pump_startup();
        let due = start + ready + Duration::from_secs_f64(f64::from(block) * 1024.0 / 48000.0);
        if let Some(wait) = due.checked_duration_since(Instant::now()) {
            std::thread::sleep(wait);
        }
    }
    let ms = |t: Duration| t.as_secs_f64() * 1000.0;
    (ms(ready), ms(heard.expect("the patch must sound")))
}

#[test]
#[ignore = "requires installed Altitude CLAP, cmrt's patch catalog and S07_NATIVE_WORK_DIR; memory audio"]
fn native_altitude_patches_show_their_own_macro_rows() {
    let _library = crate::native_library::load().unwrap();
    let root = PathBuf::from(std::env::var_os("S07_NATIVE_WORK_DIR").unwrap());
    let mut app = app(&root.join("altitude").join("config.toml"));
    app.mml_input = Default::default();
    let patches = [MACROS, NO_MACROS].map(candidate);
    add(&mut app, &installed(&patches[0]));
    let ctx = egui::Context::default();
    crate::session::headless::enable();
    let _sink = crate::session::headless::Guard;
    let mut shown = Vec::new();
    for round in 0..10 {
        for patch in &patches {
            let (ready, heard) = switch(&mut app, &ctx, patch);
            let route: f64 = crate::session::headless::spans()
                .iter()
                .filter(|(name, _)| *name == "route")
                .map(|(_, ms)| ms)
                .sum();
            let read = Instant::now();
            app.poll_macro_lane();
            println!(
                "{round} {}: ready {ready:.1} ms (route {route:.1}), heard {heard:.1} ms, rows read in {:.1} ms",
                patch.display,
                read.elapsed().as_secs_f64() * 1000.0
            );
            shown.push(rows(&app));
        }
    }
    let macros = vec![
        (1, Some("Phaser".to_owned()), Some(0)),
        (2, Some("HP".to_owned()), Some(0)),
    ];
    for pair in shown.chunks(2) {
        assert_eq!(pair, [macros.clone(), vec![]]);
    }
}

//! Installed Zebralette3 through the real browser worker and patch transaction, without a device.
use super::altitude::{rows, switch};
use super::*;

#[test]
#[ignore = "requires installed Zebralette3 CLAP, cmrt's patch catalog and S07_NATIVE_WORK_DIR; memory audio"]
fn native_zebralette3_patches_show_their_own_control_rows() {
    let _library = crate::native_library::load().unwrap();
    let root = PathBuf::from(std::env::var_os("S07_NATIVE_WORK_DIR").unwrap());
    let mut app = app(&root.join("zebralette3").join("config.toml"));
    app.mml_input = Default::default();
    let catalog = crate::patch_catalog::load().unwrap();
    let cases = [
        ("Applicant Replicant", vec![(1, "octave mix"), (2, "dry")]),
        ("Lace Curtain", vec![(1, "cutoff")]),
        ("Applicant Replicant", vec![(1, "octave mix"), (2, "dry")]),
    ];
    let find = |name: &str| {
        catalog
            .iter()
            .find(|c| {
                c.plugin_id == "com.u-he.Zebralette3" && c.display.contains(&format!("/{name}.h2p"))
            })
            .unwrap()
    };
    let first = find(cases[0].0);
    add(
        &mut app,
        &PluginKey {
            format: "CLAP".into(),
            id: first.plugin_id.clone(),
            name: "Zebralette3".into(),
            vendor: "u-he".into(),
            bundle_path: first.bundle_path.to_string_lossy().into_owned(),
        },
    );
    let ctx = egui::Context::default();
    crate::session::headless::enable();
    let _sink = crate::session::headless::Guard;
    for (name, expected) in cases {
        let (ready, heard) = switch(&mut app, &ctx, find(name));
        app.poll_macro_lane();
        println!("{name}: ready {ready:.1} ms, heard {heard:.1} ms");
        let expected: Vec<_> = expected
            .into_iter()
            .map(|(number, name)| (number, Some(name.to_owned()), None))
            .collect();
        assert_eq!(rows(&app), expected, "{name}");
        std::thread::sleep(Duration::from_millis(500));
    }
}

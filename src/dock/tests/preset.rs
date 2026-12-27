//! `layout-presets.toml`: each preset of the checked-in file shows the panes it names, one
//! that does not read is listed with its error and cannot be chosen, and a file that is not a
//! list of presets does not read.
use super::layout_file::{directory, kept, poll, root_views, text};
use super::*;
use crate::dock::picker::preset;
use egui::Key;

const VIEWS: [(&str, Pane); 4] = [
    ("playback", Pane::Playback),
    ("library", Pane::Library),
    ("routing", Pane::Routing),
    ("analysis", Pane::Analysis),
];

const PRESETS: &str = r#"
[[preset]]
name = "Alone"
[preset.root]
view = "library"

[[preset]]
name = "No library"
[preset.root]
view = "playback"

[[preset]]
name = "Placed"
[preset.main]
x = 30
y = 40
width = 900
height = 500
[preset.root]
view = "library"

[[preset]]
[preset.root]
view = "library"
"#;

/// A stand-in whose file is written, with the list of `presets` open and drawn.
fn open(dir: &std::path::Path, presets: Vec<preset::Preset>) -> (egui::Context, Fake) {
    let (ctx, mut fake) = kept(dir);
    poll(&ctx, &mut fake);
    fake.dock.pick_preset(presets);
    assert!(fake.dock.picker.active());
    // Its first frame only measures it.
    frame(&ctx, &mut fake, vec![]);
    (ctx, fake)
}

/// The text painted that starts with `prefix`, if any.
fn painted_starting(output: &egui::FullOutput, prefix: &str) -> Option<String> {
    output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text) if text.galley.job.text.starts_with(prefix) => {
                Some(text.galley.job.text.clone())
            }
            _ => None,
        })
}

#[test]
fn every_preset_of_the_file_shows_the_panes_it_names() {
    let presets = preset::load().unwrap();
    assert!(!presets.is_empty());
    let first = presets[0].layout.as_ref().unwrap();
    let first = file::read(&toml::to_string(first).unwrap()).unwrap();
    assert_eq!(
        first.text(),
        Dock::default().text(),
        "the first is the first layout"
    );
    for (index, chosen) in presets.iter().enumerate() {
        let layout = chosen.layout.as_ref().unwrap_or_else(|e| panic!("{e}"));
        let views = root_views(&toml::to_string(layout).unwrap());
        let dir = directory(&format!("preset-file-{index}"));
        let (ctx, mut fake) = open(&dir, preset::load().unwrap());
        for _ in 0..=index {
            press(&ctx, &mut fake, Key::ArrowDown);
        }
        let output = frame(&ctx, &mut fake, vec![]);
        for (view, pane) in VIEWS {
            let shown = painted(&output, pane.title()).is_some();
            let named = views.iter().any(|name| name == view);
            assert_eq!(shown, named, "{}: {view}", chosen.name);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn a_preset_that_does_not_read_shows_its_error_and_cannot_be_confirmed() {
    let dir = directory("preset-broken");
    let (ctx, mut fake) = open(&dir, preset::parse(PRESETS).unwrap());
    let written = text(&dir);
    for (steps, name) in [(2, "No library"), (1, "Placed"), (1, "#4")] {
        for _ in 0..steps {
            press(&ctx, &mut fake, Key::ArrowDown);
        }
        let output = frame(&ctx, &mut fake, vec![]);
        let error = painted_starting(&output, &format!("{name}: "));
        assert!(error.is_some(), "{name} shows why it does not read");
        let shown = root_views(&fake.dock.text());
        assert_eq!(shown, ["library"], "{name} is not shown; Alone stays");
        press(&ctx, &mut fake, Key::Enter);
        assert!(fake.dock.picker.active(), "{name} cannot be chosen");
        assert_eq!(text(&dir), written);
    }
    for _ in 0..3 {
        press(&ctx, &mut fake, Key::ArrowUp);
    }
    let output = frame(&ctx, &mut fake, vec![]);
    assert!(painted_starting(&output, "Alone: ").is_none());
    press(&ctx, &mut fake, Key::Enter);
    assert!(!fake.dock.picker.active());
    assert_eq!(root_views(&text(&dir)), ["library"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_preset_list_has_names_in_order() {
    let dir = directory("preset-list");
    let (ctx, mut fake) = open(&dir, preset::parse(PRESETS).unwrap());
    let output = frame(&ctx, &mut fake, vec![]);
    let names = [
        "Layout before preview",
        "Alone",
        "No library",
        "Placed",
        "#4",
    ];
    let tops: Vec<f32> = (names.iter())
        .map(|name| {
            painted(&output, name)
                .unwrap_or_else(|| panic!("{name}"))
                .top()
        })
        .collect();
    assert!(tops.is_sorted_by(|a, b| a < b), "{tops:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_that_is_not_a_list_of_presets_is_an_error() {
    for text in [
        "[[preset]",
        "preset = 1",
        "preset = [1]",
        "[[presets]]\nname = 'a'",
    ] {
        let error = preset::parse(text).err().expect(text);
        assert!(error.starts_with("layout-presets.toml: "), "{error}");
    }
    assert!(preset::parse("").unwrap().is_empty());
}

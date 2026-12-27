//! The kept layouts in the list: after the layout it opened on and the first layout, the
//! pinned ones first and each group newest first; a row is named with F2 and pinned with its
//! pin, both written into its file; one that does not read is not shown nor chosen.
use super::layout_file::{directory, kept, poll, root_views, text};
use super::*;
use egui::Key;
use std::path::{Path, PathBuf};

const PINNED: &str = "2026-05-01_10-00-00_001";
const UNNAMED: &str = "2026-05-02_10-00-00_001";
const RECENT: &str = "2026-05-03_10-00-00_001";
const PINNED_TEXT: &str = "pinned = true\nname = \"Library only\"\n[root]\nview = \"library\"\n";
const UNNAMED_TEXT: &str = "[root]\ncolumn = [{ view = \"playback\" }, { view = \"library\" }]\n";
const RECENT_TEXT: &str =
    "name = \"Recent\"\n[root]\nrow = [{ view = \"library\" }, { view = \"routing\" }]\n";

fn kept_file(dir: &Path, timestamp: &str) -> PathBuf {
    dir.join("layouts").join(format!("{timestamp}.toml"))
}

/// A stand-in without routing, written to the file.
fn without_routing(name: &str) -> (PathBuf, egui::Context, Fake) {
    let dir = directory(name);
    let (ctx, mut fake) = kept(&dir);
    let output = poll(&ctx, &mut fake);
    click(&ctx, &mut fake, close_button(&output, "Routing"));
    poll(&ctx, &mut fake);
    std::fs::create_dir_all(dir.join("layouts")).unwrap();
    (dir, ctx, fake)
}

/// A stand-in without routing, with three kept layouts, one pinned.
fn with_three_kept(name: &str) -> (PathBuf, egui::Context, Fake) {
    let (dir, ctx, fake) = without_routing(name);
    for (timestamp, text) in [
        (PINNED, PINNED_TEXT),
        (UNNAMED, UNNAMED_TEXT),
        (RECENT, RECENT_TEXT),
    ] {
        std::fs::write(kept_file(&dir, timestamp), text).unwrap();
    }
    (dir, ctx, fake)
}

/// Opens the list and draws it; its first frame only measures it.
fn open(ctx: &egui::Context, fake: &mut Fake) -> egui::FullOutput {
    fake.dock.pick_layout();
    assert!(fake.dock.picker.active());
    frame(ctx, fake, vec![]);
    frame(ctx, fake, vec![])
}

/// `labels` are painted, each below the one before.
fn assert_rows(output: &egui::FullOutput, labels: &[&str]) {
    let tops: Vec<f32> = (labels.iter())
        .map(|label| {
            painted(output, label)
                .unwrap_or_else(|| panic!("no row {label}"))
                .top()
        })
        .collect();
    assert!(tops.is_sorted_by(|a, b| a < b), "{labels:?} at {tops:?}");
}

/// The centers of the pins painted, top first.
fn pins(output: &egui::FullOutput) -> Vec<egui::Pos2> {
    fn find(shape: &egui::Shape, pins: &mut Vec<egui::Pos2>) {
        match shape {
            egui::Shape::Path(path) if path.closed && path.points.len() == 8 => {
                pins.push(path.points[0] + egui::vec2(4.0, 5.0));
            }
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|shape| find(shape, pins)),
            _ => {}
        }
    }
    let mut pins = vec![];
    for clipped in &output.shapes {
        find(&clipped.shape, &mut pins);
    }
    pins.sort_by(|a, b| a.y.total_cmp(&b.y));
    pins
}

/// F2, `name` typed and Enter.
fn name_selected(ctx: &egui::Context, fake: &mut Fake, name: &str) -> egui::FullOutput {
    press(ctx, fake, Key::F2);
    frame(ctx, fake, vec![egui::Event::Text(name.into())]);
    press(ctx, fake, Key::Enter);
    frame(ctx, fake, vec![])
}

#[test]
fn the_pinned_layout_comes_after_the_default_and_enter_keeps_the_one_it_opened_on() {
    let (dir, ctx, mut fake) = with_three_kept("history-order");
    let before = fake.dock.text();
    let output = open(&ctx, &mut fake);
    assert_rows(
        &output,
        &[
            "Layout before preview",
            "Default layout",
            "Library only",
            "Recent",
            UNNAMED,
        ],
    );

    press(&ctx, &mut fake, Key::ArrowDown);
    press(&ctx, &mut fake, Key::ArrowDown);
    assert_eq!(root_views(&fake.dock.text()), ["library"], "the pinned one");
    press(&ctx, &mut fake, Key::Enter);
    assert!(!fake.dock.picker.active());
    assert_eq!(root_views(&text(&dir)), ["library"]);
    let kept = history::entries(&dir.join("layouts")).unwrap();
    assert_eq!(kept.len(), 4, "the layout it opened on is kept");
    assert!(
        kept.iter()
            .any(|entry| { std::fs::read_to_string(&entry.path).unwrap() == before })
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn f2_names_the_kept_layout_selected_in_its_file() {
    let (dir, ctx, mut fake) = with_three_kept("history-name");
    open(&ctx, &mut fake);
    for _ in 0..4 {
        press(&ctx, &mut fake, Key::ArrowDown);
    }
    let shown = fake.dock.text();
    let output = name_selected(&ctx, &mut fake, "作業用");
    assert!(fake.dock.picker.active(), "still open");
    assert!(painted(&output, "作業用").is_some());
    assert!(painted(&output, UNNAMED).is_none());
    assert_eq!(
        std::fs::read_to_string(kept_file(&dir, UNNAMED)).unwrap(),
        format!("name = \"作業用\"\n{UNNAMED_TEXT}"),
        "its layout's text is left as it was"
    );
    assert_eq!(fake.dock.text(), shown);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn naming_the_layout_it_opened_on_keeps_it_once_under_that_name() {
    let (dir, ctx, mut fake) = with_three_kept("history-name-original");
    let before = fake.dock.text();
    open(&ctx, &mut fake);
    let output = name_selected(&ctx, &mut fake, "普段");
    assert!(painted(&output, "普段  ·  Layout before preview").is_some());
    let named = history::entries(&dir.join("layouts")).unwrap();
    assert_eq!(named.len(), 4);
    assert_eq!(named[0].name(), Some("普段"));
    assert_eq!(
        std::fs::read_to_string(&named[0].path).unwrap(),
        format!("name = \"普段\"\n{before}")
    );

    // Chosen away from it, it is not kept again.
    press(&ctx, &mut fake, Key::ArrowDown);
    press(&ctx, &mut fake, Key::Enter);
    assert!(!fake.dock.picker.active());
    assert_eq!(history::entries(&dir.join("layouts")).unwrap().len(), 4);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_pin_moves_its_layout_up_and_is_written_into_its_file() {
    let (dir, ctx, mut fake) = with_three_kept("history-pin");
    let output = open(&ctx, &mut fake);
    let icons = pins(&output);
    assert_eq!(icons.len(), 3);
    // The pin of "Recent", the second kept row.
    let output = click(&ctx, &mut fake, icons[1]);
    assert_rows(
        &output,
        &["Default layout", "Recent", "Library only", UNNAMED],
    );
    assert_eq!(
        std::fs::read_to_string(kept_file(&dir, RECENT)).unwrap(),
        format!("pinned = true\n{RECENT_TEXT}")
    );

    // Unpinned, it goes back below.
    let output = click(&ctx, &mut fake, pins(&output)[0]);
    assert_rows(&output, &["Library only", "Recent", UNNAMED]);
    assert_eq!(
        std::fs::read_to_string(kept_file(&dir, RECENT)).unwrap(),
        format!("pinned = false\n{RECENT_TEXT}")
    );
    assert!(fake.dock.picker.active());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_kept_layout_that_does_not_read_is_not_shown_nor_chosen() {
    let (dir, ctx, mut fake) = without_routing("history-unread");
    let before = fake.dock.text();
    let written = text(&dir);
    std::fs::write(kept_file(&dir, RECENT), "[root]\nview = \"mixer\"\n").unwrap();
    open(&ctx, &mut fake);

    press(&ctx, &mut fake, Key::ArrowDown);
    press(&ctx, &mut fake, Key::ArrowDown);
    let output = press(&ctx, &mut fake, Key::Enter);
    let error = (output.shapes.iter()).find_map(|clipped| match &clipped.shape {
        egui::Shape::Text(text) if text.galley.job.text.contains("mixer") => {
            Some(text.galley.job.text.clone())
        }
        _ => None,
    });
    assert!(error.is_some_and(|error| error.starts_with(RECENT)), "why");
    assert!(fake.dock.picker.active(), "not chosen");
    assert_eq!(
        fake.dock.text(),
        Dock::default().text(),
        "the row before stays"
    );
    assert_eq!(text(&dir), written);

    press(&ctx, &mut fake, Key::Escape);
    assert_eq!(fake.dock.text(), before);
    let _ = std::fs::remove_dir_all(&dir);
}

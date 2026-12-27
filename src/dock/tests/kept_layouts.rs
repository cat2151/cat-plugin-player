//! The layout the exit, an edit of the file or a row chosen from the list replaces goes into
//! the history beside the file first, once per layout; a row is not chosen while it cannot be.
use super::layout_file::{directory, edit, kept, poll, root_views, text};
use super::*;
use egui::Key;
use std::path::{Path, PathBuf};

fn history(dir: &Path) -> PathBuf {
    dir.join("layouts")
}

/// The texts kept in the history, oldest first; none when it is absent.
fn snapshots(dir: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(history(dir)) else {
        return vec![];
    };
    let mut paths: Vec<_> = entries
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|e| e == "toml"))
        .collect();
    paths.sort();
    paths
        .iter()
        .map(|path| std::fs::read_to_string(path).unwrap())
        .collect()
}

/// A text painted that holds `part`.
fn painted_with(output: &egui::FullOutput, part: &str) -> Option<String> {
    output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text) if text.galley.job.text.contains(part) => {
                Some(text.galley.job.text.clone())
            }
            _ => None,
        })
}

#[test]
fn the_exit_keeps_its_layout_once_and_the_polls_keep_none() {
    let dir = directory("kept-exit");
    let (ctx, mut fake) = kept(&dir);
    let output = poll(&ctx, &mut fake);
    click(&ctx, &mut fake, close_button(&output, "Routing"));
    poll(&ctx, &mut fake);
    assert_eq!(root_views(&text(&dir)), ["analysis", "library", "playback"]);
    assert!(snapshots(&dir).is_empty(), "a poll keeps nothing");

    fake.dock.save_layout().unwrap();
    assert_eq!(snapshots(&dir), [fake.dock.text()]);
    assert_eq!(text(&dir), fake.dock.text());
    fake.dock.save_layout().unwrap();
    assert_eq!(snapshots(&dir).len(), 1, "the same layout is kept once");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_edit_of_the_file_keeps_the_layout_it_replaces() {
    let dir = directory("kept-edit");
    let (ctx, mut fake) = kept(&dir);
    poll(&ctx, &mut fake);
    let before = fake.dock.text();
    edit(&dir, "[root]\nview = \"library\"\n");
    poll(&ctx, &mut fake);
    assert!(!fake.dock.has(Pane::Playback), "the edit is applied");
    assert_eq!(snapshots(&dir), [before]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_row_chosen_keeps_the_layout_the_list_opened_on() {
    let dir = directory("kept-chosen");
    let (ctx, mut fake) = kept(&dir);
    let output = poll(&ctx, &mut fake);
    click(&ctx, &mut fake, close_button(&output, "Routing"));
    poll(&ctx, &mut fake);
    let before = fake.dock.text();
    fake.dock.pick_layout();
    press(&ctx, &mut fake, Key::ArrowDown);
    press(&ctx, &mut fake, Key::Enter);
    assert!(!fake.dock.picker.active());
    assert_eq!(snapshots(&dir), [before]);
    assert_eq!(text(&dir), Dock::default().text());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn without_a_history_a_row_is_not_chosen_and_escape_still_puts_back_the_layout() {
    let dir = directory("kept-blocked");
    let (ctx, mut fake) = kept(&dir);
    let output = poll(&ctx, &mut fake);
    click(&ctx, &mut fake, close_button(&output, "Routing"));
    poll(&ctx, &mut fake);
    let before = fake.dock.text();
    let written = text(&dir);
    // A file where the history's directory goes.
    std::fs::write(history(&dir), "").unwrap();

    fake.dock.pick_layout();
    press(&ctx, &mut fake, Key::ArrowDown);
    press(&ctx, &mut fake, Key::Enter);
    let output = frame(&ctx, &mut fake, vec![]);
    assert!(fake.dock.picker.active(), "not chosen");
    assert!(painted_with(&output, "layouts").is_some(), "why is shown");
    assert_eq!(text(&dir), written);

    press(&ctx, &mut fake, Key::Escape);
    assert!(!fake.dock.picker.active());
    assert_eq!(fake.dock.text(), before);
    poll(&ctx, &mut fake);
    assert_eq!(text(&dir), written);

    // An edit is applied and why its layout was not kept is shown; the exit writes the file
    // and tells it was not kept.
    edit(&dir, "[root]\nview = \"library\"\n");
    let output = poll(&ctx, &mut fake);
    assert!(!fake.dock.has(Pane::Playback));
    let red = painted_with(&output, "layouts").expect("a red line");
    let library = painted(&output, "Favorites").expect("the library drawn");
    let red_at = (output.shapes.iter())
        .find_map(|c| match &c.shape {
            egui::Shape::Text(t) if t.galley.job.text == red => Some(t.pos),
            _ => None,
        })
        .unwrap();
    assert!(red_at.y < library.top(), "above the library");
    fake.dock.open(Pane::Playback);
    assert!(fake.dock.save_layout().is_err());
    assert!(root_views(&text(&dir)).contains(&"playback".to_owned()));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_row_is_not_chosen_over_an_edit_made_while_the_list_was_open() {
    let dir = directory("kept-changed");
    let (ctx, mut fake) = kept(&dir);
    poll(&ctx, &mut fake);
    fake.dock.pick_layout();
    press(&ctx, &mut fake, Key::ArrowDown);
    let edited = "[root]\nview = \"library\"\n";
    edit(&dir, edited);
    press(&ctx, &mut fake, Key::Enter);
    let output = frame(&ctx, &mut fake, vec![]);
    assert!(fake.dock.picker.active());
    assert!(painted_with(&output, "changed outside the app").is_some());
    assert_eq!(text(&dir), edited, "the edit is left");

    press(&ctx, &mut fake, Key::Escape);
    poll(&ctx, &mut fake);
    assert!(!fake.dock.has(Pane::Playback), "the edit is applied after");
    let _ = std::fs::remove_dir_all(&dir);
}

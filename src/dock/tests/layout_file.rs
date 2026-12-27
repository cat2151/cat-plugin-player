//! `layout-auto.toml`: a change of the layout is written at the next poll, an edit of the file
//! is applied at the next poll, a text that does not read is shown and left alone, and the
//! layout written reads back the same.
use super::float::{last_window, native_windows};
use super::*;
use egui::{Key, Modifiers};
use std::path::{Path, PathBuf};

/// An empty scratch directory of its own.
pub(super) fn directory(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cat-dock-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A stand-in past its first frames, keeping its layout in `dir`.
pub(super) fn kept(dir: &Path) -> (egui::Context, Fake) {
    let ctx = egui::Context::default();
    let mut fake = Fake::default();
    fake.dock.keep_layout_in(dir);
    frame(&ctx, &mut fake, vec![]);
    frame(&ctx, &mut fake, vec![]);
    (ctx, fake)
}

/// A frame that polls the file, and one to draw what it read.
pub(super) fn poll(ctx: &egui::Context, fake: &mut Fake) -> egui::FullOutput {
    fake.dock.poll_now();
    frame(ctx, fake, vec![]);
    frame(ctx, fake, vec![])
}

pub(super) fn text(dir: &Path) -> String {
    std::fs::read_to_string(dir.join(persist::NAME)).unwrap()
}

pub(super) fn edit(dir: &Path, text: &str) {
    std::fs::write(dir.join(persist::NAME), text).unwrap();
}

/// The red line above the library, if it was painted.
fn red_line(output: &egui::FullOutput) -> Option<String> {
    output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text) if text.galley.job.text.starts_with(persist::NAME) => {
                Some(text.galley.job.text.clone())
            }
            _ => None,
        })
}

/// The views under `[root]` of the file's text.
pub(super) fn root_views(text: &str) -> Vec<String> {
    let table: toml::Table = toml::from_str(text).unwrap();
    let mut views = vec![];
    fn visit(value: &toml::Value, views: &mut Vec<String>) {
        match value {
            toml::Value::Table(t) => {
                if let Some(view) = t.get("view").and_then(toml::Value::as_str) {
                    views.push(view.to_owned());
                }
                t.values().for_each(|v| visit(v, views));
            }
            toml::Value::Array(a) => a.iter().for_each(|v| visit(v, views)),
            _ => {}
        }
    }
    visit(&table["root"], &mut views);
    views.sort();
    views
}

#[test]
fn a_closed_pane_leaves_the_root_of_the_file_at_the_next_poll() {
    let dir = directory("closed");
    let (ctx, mut fake) = kept(&dir);
    let output = poll(&ctx, &mut fake);
    assert_eq!(
        root_views(&text(&dir)),
        ["analysis", "library", "playback", "routing"]
    );
    click(&ctx, &mut fake, close_button(&output, "Routing"));
    assert!(!fake.dock.has(Pane::Routing));
    // Not before the poll.
    assert!(root_views(&text(&dir)).contains(&"routing".to_owned()));
    poll(&ctx, &mut fake);
    assert_eq!(root_views(&text(&dir)), ["analysis", "library", "playback"]);
    // The file is kept outside a poll too, at exit.
    let output = frame(&ctx, &mut fake, vec![]);
    click(&ctx, &mut fake, close_button(&output, "Playback"));
    fake.dock.save_layout().unwrap();
    assert_eq!(root_views(&text(&dir)), ["analysis", "library"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_window_written_in_the_file_opens_where_it_says_at_the_next_poll() {
    let dir = directory("window");
    let ctx = egui::Context::default();
    native_windows(&ctx);
    let mut fake = Fake::default();
    fake.dock.keep_layout_in(&dir);
    frame(&ctx, &mut fake, vec![]);
    poll(&ctx, &mut fake);
    edit(
        &dir,
        "[root]\ncolumn = [{ view = \"playback\" }, { view = \"library\" }]\n\n\
         [[window]]\nview = \"analysis\"\nx = 100\ny = 50\nwidth = 500\nheight = 300\n\n\
         [[window]]\nrow = [{ view = \"routing\" }]\n",
    );
    let output = poll(&ctx, &mut fake);
    assert_eq!(fake.dock.floating_panes(), [Pane::Analysis, Pane::Routing]);
    assert_eq!(fake.dock.host_of(Pane::Library), Some(Host::Main));
    assert!(painted(&output, "scope").is_none());
    // The routing's window is drawn last.
    let (title, _) = last_window();
    assert_eq!(title, "Routing");
    let (title, analysis) = last_window();
    assert_eq!(title, "Analysis");
    assert!(painted(&analysis, "scope").is_some());
    // Where the windows are goes back into the file, the one the text did not place too.
    poll(&ctx, &mut fake);
    let written = text(&dir);
    let routing = written
        .split("[[window]]")
        .find(|w| w.contains("view = \"routing\""))
        .unwrap();
    assert!(
        routing.contains("x = 0\ny = 0\nwidth = 480\nheight = 360"),
        "{written}"
    );
    assert!(
        written.contains(
            "[[window]]\nview = \"analysis\"\nx = 100\ny = 50\nwidth = 500\nheight = 300\n"
        ),
        "{written}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_text_that_does_not_read_is_shown_and_left_until_it_is_fixed() {
    let dir = directory("unread");
    let (ctx, mut fake) = kept(&dir);
    poll(&ctx, &mut fake);
    let before = fake.dock.text();
    for (wrong, why) in [
        ("[root]\nview = \"mixer\"\n", "no view \"mixer\""),
        (
            "[root]\nrow = [{ view = \"playback\" }, { view = \"routing\" }]\n",
            "view \"library\" is missing",
        ),
        (
            "[main]\nx = 0\ny = 0\nwidth = 900\nheight = 600\n\n[root]\nview = \"library\"\n",
            "main cannot be here",
        ),
    ] {
        edit(&dir, wrong);
        let output = poll(&ctx, &mut fake);
        let red = red_line(&output).unwrap_or_else(|| panic!("no red line for {wrong}"));
        assert!(red.contains(why), "{red}");
        let library = painted(&output, "Favorites").expect("the library drawn");
        let red_at = (output.shapes.iter())
            .find_map(|c| match &c.shape {
                egui::Shape::Text(t) if t.galley.job.text == red => Some(t.pos),
                _ => None,
            })
            .unwrap();
        assert!(red_at.y < library.top(), "above the library");
        assert_eq!(fake.dock.text(), before, "the layout is unchanged");
        assert_eq!(text(&dir), wrong, "the text is left as written");
    }
    edit(
        &dir,
        "[root]\nrow = [{ view = \"library\" }, { view = \"routing\" }]\n",
    );
    let output = poll(&ctx, &mut fake);
    assert!(red_line(&output).is_none());
    assert!(!fake.dock.has(Pane::Playback));
    assert!(!fake.dock.has(Pane::Analysis));
    assert!(painted(&output, "Bypass effects").is_some());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_layout_written_reads_back_the_same_with_its_folded_group() {
    let dir = directory("same");
    let (ctx, mut fake) = kept(&dir);
    for modifiers in [Modifiers::NONE, Modifiers::CTRL] {
        frame(&ctx, &mut fake, tap(Key::F6, modifiers));
        frame(&ctx, &mut fake, vec![]);
    }
    assert!(fake.dock.is_folded(Pane::Routing));
    fake.dock.floated = fake.dock.tree.tiles.find_pane(&Pane::Playback);
    frame(&ctx, &mut fake, vec![]);
    assert_eq!(fake.dock.floating_panes(), [Pane::Playback]);
    poll(&ctx, &mut fake);
    let written = text(&dir);
    assert!(
        written.starts_with("folded_tabs = [[{ view = \"routing\" }]]"),
        "{written}"
    );
    assert!(
        written.contains("[[window]]\nview = \"playback\""),
        "{written}"
    );

    let (_, again) = kept(&dir);
    assert!(again.dock.is_folded(Pane::Routing));
    assert_eq!(again.dock.floating_panes(), [Pane::Playback]);
    assert_eq!(again.dock.text(), fake.dock.text());
    let _ = std::fs::remove_dir_all(&dir);
}

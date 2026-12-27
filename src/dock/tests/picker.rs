//! The list a layout is chosen from: ↓ shows the row's layout without writing it, Esc puts
//! back the one it opened on, Enter writes the one shown, and the file is left alone while it
//! is open.
use super::layout_file::{directory, edit, kept, poll, root_views, text};
use super::*;
use egui::Key;

/// A stand-in keeping its layout in `dir`, without routing, written to the file.
fn without_routing(dir: &std::path::Path) -> (egui::Context, Fake) {
    let (ctx, mut fake) = kept(dir);
    let output = poll(&ctx, &mut fake);
    click(&ctx, &mut fake, close_button(&output, "Routing"));
    poll(&ctx, &mut fake);
    assert_eq!(root_views(&text(dir)), ["analysis", "library", "playback"]);
    (ctx, fake)
}

#[test]
fn a_row_is_shown_unwritten_and_escape_puts_back_the_layout_it_opened_on() {
    let dir = directory("picker-escape");
    let (ctx, mut fake) = without_routing(&dir);
    let before = fake.dock.text();
    let written = text(&dir);
    fake.dock.pick_layout();
    assert!(fake.dock.picker.active());
    // Its first frame only measures it.
    frame(&ctx, &mut fake, vec![]);
    let output = frame(&ctx, &mut fake, vec![]);
    assert!(painted(&output, "Layout before preview").is_some());
    assert!(painted(&output, "Default layout").is_some());

    press(&ctx, &mut fake, Key::ArrowDown);
    assert!(fake.dock.has(Pane::Routing), "the default layout is shown");
    assert_eq!(fake.dock.text(), Dock::default().text());
    poll(&ctx, &mut fake);
    assert_eq!(text(&dir), written, "a row shown is not written");

    press(&ctx, &mut fake, Key::Escape);
    assert!(!fake.dock.picker.active());
    assert!(!fake.dock.has(Pane::Routing));
    assert_eq!(fake.dock.text(), before);
    poll(&ctx, &mut fake);
    assert_eq!(text(&dir), written);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn enter_writes_the_layout_shown_and_up_goes_back_to_the_one_it_opened_on() {
    let dir = directory("picker-enter");
    let (ctx, mut fake) = without_routing(&dir);
    let before = fake.dock.text();
    let written = text(&dir);
    fake.dock.pick_layout();
    press(&ctx, &mut fake, Key::ArrowDown);
    press(&ctx, &mut fake, Key::ArrowUp);
    assert!(fake.dock.picker.active());
    assert_eq!(fake.dock.text(), before);
    // Enter on the layout it opened on writes nothing.
    press(&ctx, &mut fake, Key::Enter);
    assert!(!fake.dock.picker.active());
    assert_eq!(text(&dir), written);

    fake.dock.pick_layout();
    press(&ctx, &mut fake, Key::ArrowDown);
    press(&ctx, &mut fake, Key::Enter);
    assert!(!fake.dock.picker.active());
    assert_eq!(text(&dir), Dock::default().text());
    assert_eq!(fake.dock.text(), Dock::default().text());
    // The poll after it keeps it.
    poll(&ctx, &mut fake);
    assert!(fake.dock.has(Pane::Routing));
    assert_eq!(text(&dir), Dock::default().text());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn escape_brings_back_the_os_window_the_row_shown_had_closed() {
    let dir = directory("picker-window");
    let (ctx, mut fake) = kept(&dir);
    fake.dock.floated = fake.dock.tree.tiles.find_pane(&Pane::Playback);
    frame(&ctx, &mut fake, vec![]);
    poll(&ctx, &mut fake);
    assert_eq!(fake.dock.floating_panes(), [Pane::Playback]);
    let before = fake.dock.text();
    fake.dock.pick_layout();
    press(&ctx, &mut fake, Key::ArrowDown);
    assert!(fake.dock.floating_panes().is_empty());
    press(&ctx, &mut fake, Key::Escape);
    assert_eq!(fake.dock.floating_panes(), [Pane::Playback]);
    assert_eq!(fake.dock.text(), before);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_edit_of_the_file_waits_until_the_list_closes() {
    let dir = directory("picker-edit");
    let (ctx, mut fake) = kept(&dir);
    poll(&ctx, &mut fake);
    fake.dock.pick_layout();
    frame(&ctx, &mut fake, vec![]);
    let edited = "[root]\nview = \"library\"\n";
    edit(&dir, edited);
    poll(&ctx, &mut fake);
    assert!(
        fake.dock.has(Pane::Playback),
        "not applied while it is open"
    );
    assert_eq!(text(&dir), edited, "nor written over");

    press(&ctx, &mut fake, Key::Escape);
    poll(&ctx, &mut fake);
    assert!(!fake.dock.has(Pane::Playback));
    assert_eq!(root_views(&text(&dir)), ["library"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_list_does_not_open_without_a_file_that_reads() {
    let mut dock = Dock::default();
    dock.pick_layout();
    assert!(!dock.picker.active(), "no file");

    let dir = directory("picker-unread");
    let (ctx, mut fake) = kept(&dir);
    edit(&dir, "[root]\nview = \"mixer\"\n");
    poll(&ctx, &mut fake);
    assert!(fake.dock.layout_error().is_some());
    fake.dock.pick_layout();
    assert!(!fake.dock.picker.active());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn d_then_h_opens_the_list_and_its_row_chosen_is_written() {
    let dir = directory("picker-menu-key");
    let (ctx, mut fake) = without_routing(&dir);
    press(&ctx, &mut fake, Key::D);
    press(&ctx, &mut fake, Key::H);
    assert!(fake.dock.picker.active());
    frame(&ctx, &mut fake, vec![]);
    press(&ctx, &mut fake, Key::ArrowDown);
    assert!(fake.dock.has(Pane::Routing), "the default layout is shown");
    press(&ctx, &mut fake, Key::Enter);
    assert!(!fake.dock.picker.active());
    assert_eq!(fake.dock.text(), Dock::default().text());
    assert_eq!(text(&dir), Dock::default().text());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn d_then_l_opens_the_presets_of_the_file_and_the_one_chosen_is_written() {
    let dir = directory("preset-menu-key");
    let (ctx, mut fake) = without_routing(&dir);
    press(&ctx, &mut fake, Key::D);
    press(&ctx, &mut fake, Key::L);
    assert!(fake.dock.picker.active());
    let output = frame(&ctx, &mut fake, vec![]);
    assert!(painted(&output, "Layout before preview").is_some());
    assert!(painted(&output, "Default layout").is_none(), "the presets");
    let presets = crate::dock::picker::preset::load().unwrap();
    let chosen = presets[1].read().unwrap().text();
    press(&ctx, &mut fake, Key::ArrowDown);
    press(&ctx, &mut fake, Key::ArrowDown);
    assert_eq!(fake.dock.text(), chosen, "{} is shown", presets[1].name);
    press(&ctx, &mut fake, Key::Enter);
    assert!(!fake.dock.picker.active());
    assert_eq!(fake.dock.text(), chosen);
    assert_eq!(text(&dir), chosen);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_menu_items_are_listed_only_while_the_layout_is_kept_in_a_file() {
    for (item, key) in [
        ("Layout history (H)", Key::H),
        ("Layout presets (L)", Key::L),
    ] {
        menu_item_is_listed_only_while_the_layout_is_kept_in_a_file(item, key);
    }
}

fn menu_item_is_listed_only_while_the_layout_is_kept_in_a_file(item: &str, key: Key) {
    let ctx = egui::Context::default();
    let mut fake = Fake::default();
    frame(&ctx, &mut fake, vec![]);
    let output = frame(&ctx, &mut fake, vec![]);
    let output = click(&ctx, &mut fake, crate::hamburger::painted_center(&output));
    let help = crate::i18n::t("menu_help");
    assert!(painted(&output, help).is_some(), "the menu is open");
    assert!(painted(&output, item).is_none(), "no file");
    press(&ctx, &mut fake, key);
    assert!(!fake.dock.picker.active());

    let dir = directory(&format!("picker-menu-item-{key:?}"));
    let (ctx, mut fake) = kept(&dir);
    let output = frame(&ctx, &mut fake, vec![]);
    let output = click(&ctx, &mut fake, crate::hamburger::painted_center(&output));
    let item = painted(&output, item).expect("the menu lists the list of layouts");
    click(&ctx, &mut fake, item.center());
    assert!(fake.dock.picker.active());
    let _ = std::fs::remove_dir_all(&dir);
}

const LIBRARY_ONLY: &str = "[root]\nview = \"library\"\n";
const LIBRARY_AND_ANALYSIS: &str = "[root]\nrow = [{ width = 2, view = \"library\" }, \
                                    { width = 1, view = \"analysis\" }]\n";

fn presets(layouts: &[(&str, &str)]) -> Vec<crate::dock::picker::preset::Preset> {
    (layouts.iter())
        .map(|(name, text)| crate::dock::picker::preset::Preset {
            name: (*name).to_owned(),
            layout: toml::from_str(text).map_err(|error| error.to_string()),
        })
        .collect()
}

/// A stand-in whose file is written, with the list of two presets open and drawn.
fn presets_open(dir: &std::path::Path) -> (egui::Context, Fake, egui::FullOutput) {
    let (ctx, mut fake) = kept(dir);
    poll(&ctx, &mut fake);
    fake.dock.pick_preset(presets(&[
        ("Library only", LIBRARY_ONLY),
        ("Library and analysis", LIBRARY_AND_ANALYSIS),
    ]));
    assert!(fake.dock.picker.active());
    // Its first frame only measures it.
    frame(&ctx, &mut fake, vec![]);
    let output = frame(&ctx, &mut fake, vec![]);
    (ctx, fake, output)
}

#[test]
fn a_preview_is_not_written_while_the_list_is_open() {
    let dir = directory("preset-preview");
    let (ctx, mut fake, output) = presets_open(&dir);
    let before = fake.dock.text();
    let written = text(&dir);
    assert!(painted(&output, "Layout before preview").is_some());
    assert!(painted(&output, "Library only").is_some());
    assert!(painted(&output, "Library and analysis").is_some());
    assert!(
        painted(&output, "Default layout").is_none(),
        "no history row"
    );
    assert!(
        painted(&output, "Edit name").is_none(),
        "presets are not named"
    );

    press(&ctx, &mut fake, Key::ArrowDown);
    assert_eq!(root_views(&fake.dock.text()), ["library"]);
    poll(&ctx, &mut fake);
    assert_eq!(text(&dir), written, "a preset shown is not written");
    press(&ctx, &mut fake, Key::ArrowDown);
    assert_eq!(root_views(&fake.dock.text()), ["analysis", "library"]);
    // The last row stays selected.
    press(&ctx, &mut fake, Key::ArrowDown);
    assert_eq!(root_views(&fake.dock.text()), ["analysis", "library"]);
    poll(&ctx, &mut fake);
    assert_eq!(text(&dir), written);

    press(&ctx, &mut fake, Key::Escape);
    assert!(!fake.dock.picker.active());
    assert_eq!(fake.dock.text(), before);
    poll(&ctx, &mut fake);
    assert_eq!(text(&dir), written);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn enter_writes_the_preset_shown() {
    let dir = directory("preset-enter");
    let (ctx, mut fake, _) = presets_open(&dir);
    press(&ctx, &mut fake, Key::ArrowDown);
    press(&ctx, &mut fake, Key::ArrowDown);
    press(&ctx, &mut fake, Key::Enter);
    assert!(!fake.dock.picker.active());
    let chosen = file::read(LIBRARY_AND_ANALYSIS).unwrap().text();
    assert_eq!(text(&dir), chosen);
    assert_eq!(fake.dock.text(), chosen);
    poll(&ctx, &mut fake);
    assert_eq!(text(&dir), chosen, "the poll after it keeps it");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_edit_of_the_file_waits_until_the_list_of_presets_closes() {
    let dir = directory("preset-edit");
    let (ctx, mut fake, _) = presets_open(&dir);
    press(&ctx, &mut fake, Key::ArrowDown);
    let edited = "[root]\nview = \"library\"\n[[window]]\nview = \"playback\"\n";
    edit(&dir, edited);
    poll(&ctx, &mut fake);
    assert!(
        !fake.dock.has(Pane::Playback),
        "not applied while it is open"
    );
    assert_eq!(text(&dir), edited, "nor written over");

    press(&ctx, &mut fake, Key::Escape);
    poll(&ctx, &mut fake);
    assert_eq!(fake.dock.floating_panes(), [Pane::Playback]);
    assert_eq!(root_views(&text(&dir)), ["library"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn exit_with_the_list_open_writes_the_layout_it_opened_on() {
    let dir = directory("picker-exit");
    let (ctx, mut fake) = without_routing(&dir);
    let written = text(&dir);
    fake.dock.pick_layout();
    press(&ctx, &mut fake, Key::ArrowDown);
    fake.dock.save_layout().unwrap();
    assert!(!fake.dock.picker.active());
    assert!(!fake.dock.has(Pane::Routing));
    assert_eq!(text(&dir), written);
    let _ = std::fs::remove_dir_all(&dir);
}

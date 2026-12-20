//! Folding a group into a strip, and F6 / Shift+F6 / Ctrl+F6 / Ctrl+Shift+F6.
use super::*;
use egui::{Key, Modifiers};

fn keys(ctx: &egui::Context, fake: &mut Fake, key: Key, m: Modifiers) -> egui::FullOutput {
    frame(ctx, fake, tap(key, m));
    frame(ctx, fake, vec![])
}

fn group(dock: &Dock, pane: Pane) -> egui::Rect {
    let tiles = &dock.tree.tiles;
    let group = tiles.parent_of(tiles.find_pane(&pane).unwrap()).unwrap();
    tiles.rect(group).unwrap()
}

/// The middles of the chevrons painted.
fn chevrons(output: &egui::FullOutput) -> Vec<egui::Pos2> {
    (output.shapes.iter())
        .filter_map(|c| match &c.shape {
            egui::Shape::Path(p) if p.points.len() == 3 && p.stroke.width == 1.75 => {
                Some(p.points[1])
            }
            _ => None,
        })
        .collect()
}

/// How many times `label` was painted.
fn count(output: &egui::FullOutput, label: &str) -> usize {
    (output.shapes.iter())
        .filter(|c| matches!(&c.shape, egui::Shape::Text(t) if t.galley.job.text == label))
        .count()
}

fn started() -> (egui::Context, Fake) {
    let ctx = egui::Context::default();
    let mut fake = Fake::default();
    frame(&ctx, &mut fake, vec![]);
    frame(&ctx, &mut fake, vec![]);
    (ctx, fake)
}

#[test]
fn f6_moves_between_groups_and_ctrl_f6_folds_and_unfolds_the_focused_one() {
    let (ctx, mut fake) = started();
    assert_eq!(fake.dock.focused(Host::Main), Some(Pane::Library));
    keys(&ctx, &mut fake, Key::F6, Modifiers::NONE);
    assert_eq!(fake.dock.focused(Host::Main), Some(Pane::Routing));
    keys(&ctx, &mut fake, Key::F6, Modifiers::SHIFT);
    assert_eq!(fake.dock.focused(Host::Main), Some(Pane::Library));
    keys(&ctx, &mut fake, Key::F6, Modifiers::NONE);

    let output = keys(&ctx, &mut fake, Key::F6, Modifiers::CTRL);
    assert!(fake.dock.is_folded(Pane::Routing));
    assert!(painted(&output, "Bypass effects").is_none());
    assert!(painted(&output, "Routing").is_some(), "the strip's title");
    let strip = group(&fake.dock, Pane::Routing);
    assert!((strip.height() - TAB_BAR).abs() < 1.0, "{strip:?}");
    // The analysis below takes the height left.
    let analysis = group(&fake.dock, Pane::Analysis);
    assert!(analysis.height() > 500.0, "{analysis:?}");
    // The folded pane's keys still work, and F6 is not one of them.
    press(&ctx, &mut fake, Key::B);
    assert_eq!(fake.bypass_keys, 1);

    let output = keys(&ctx, &mut fake, Key::F6, Modifiers::CTRL);
    assert!(!fake.dock.is_folded(Pane::Routing));
    assert!(painted(&output, "Bypass effects").is_some());
    assert!(group(&fake.dock, Pane::Routing).height() > 100.0);
}

#[test]
fn f6_passes_over_a_strip() {
    let (ctx, mut fake) = started();
    keys(&ctx, &mut fake, Key::F6, Modifiers::NONE);
    keys(&ctx, &mut fake, Key::F6, Modifiers::CTRL);
    assert!(fake.dock.is_folded(Pane::Routing));
    // Analysis, then round to playback and the library, never the routing strip.
    for pane in [
        Pane::Analysis,
        Pane::Playback,
        Pane::Library,
        Pane::Analysis,
    ] {
        keys(&ctx, &mut fake, Key::F6, Modifiers::NONE);
        assert_eq!(fake.dock.focused(Host::Main), Some(pane));
    }
}

#[test]
fn a_chevron_folds_its_group_and_the_strip_unfolds_it() {
    let (ctx, mut fake) = started();
    let output = frame(&ctx, &mut fake, vec![]);
    let marks = chevrons(&output);
    assert_eq!(marks.len(), 4, "{marks:?}");
    let analysis = group(&fake.dock, Pane::Analysis);
    let button = analysis.min + egui::Vec2::splat(TAB_BAR / 2.0);
    assert!(marks.iter().any(|m| m.distance(button) < 6.0), "{marks:?}");
    let output = click(&ctx, &mut fake, button);
    assert!(fake.dock.is_folded(Pane::Analysis));
    assert!(painted(&output, "scope").is_none());
    let strip = group(&fake.dock, Pane::Analysis);
    assert!((strip.height() - TAB_BAR).abs() < 1.0, "{strip:?}");
    let output = click(&ctx, &mut fake, strip.center());
    assert!(!fake.dock.is_folded(Pane::Analysis));
    let output = if painted(&output, "scope").is_some() {
        output
    } else {
        frame(&ctx, &mut fake, vec![])
    };
    assert!(painted(&output, "scope").is_some());
}

#[test]
fn the_finder_folds_a_group_by_part_of_its_name() {
    let (ctx, mut fake) = started();
    let output = keys(&ctx, &mut fake, Key::F6, Modifiers::CTRL | Modifiers::SHIFT);
    assert!(fake.dock.finding());
    // Each name on its tab and on its row of the finder.
    for name in ["Playback", "Library", "Routing", "Analysis"] {
        assert_eq!(count(&output, name), 2, "{name}");
    }
    let typed = [Key::R, Key::O, Key::U]
        .into_iter()
        .flat_map(|k| tap(k, Modifiers::NONE))
        .chain([egui::Event::Text("rou".into())])
        .collect();
    frame(&ctx, &mut fake, typed);
    let output = frame(&ctx, &mut fake, vec![]);
    assert_eq!(count(&output, "Routing"), 2, "the matching row");
    assert_eq!(count(&output, "Analysis"), 1, "no row");
    keys(&ctx, &mut fake, Key::Enter, Modifiers::NONE);
    assert!(!fake.dock.finding());
    assert!(fake.dock.is_folded(Pane::Routing));
    assert!(!fake.dock.is_folded(Pane::Library));
}

#[test]
fn a_menu_key_unfolds_the_pane_holding_the_menu() {
    let (ctx, mut fake) = started();
    for _ in 0..2 {
        keys(&ctx, &mut fake, Key::F6, Modifiers::NONE);
    }
    assert_eq!(fake.dock.focused(Host::Main), Some(Pane::Analysis));
    keys(&ctx, &mut fake, Key::F6, Modifiers::CTRL);
    assert!(fake.dock.is_folded(Pane::Analysis));
    let output = press(&ctx, &mut fake, Key::A);
    assert!(!fake.dock.is_folded(Pane::Analysis));
    assert!(painted(&output, "Show analysis labels (A)").is_some());
}

#[test]
#[ignore = "creates native host/audio device; no installed plugins required"]
fn native_app_finder_takes_the_typed_keys_and_a_folded_playback_keeps_its_keys() {
    let (_library, mut app) = native_app();
    let ctx = egui::Context::default();
    let draw = |app: &mut crate::App, events| draw_app(&ctx, app, events);
    draw(&mut app, vec![]);
    draw(&mut app, vec![]);
    draw(&mut app, tap(Key::F6, Modifiers::CTRL | Modifiers::SHIFT));
    draw(&mut app, vec![]);
    assert!(app.dock.finding());
    let sequence = app.selected_sequence;
    let tab = (app.favorites.show, app.favorites.show_history);
    // S, L and A are keys of the window; typed into the finder they are only its query.
    let typed = [Key::P, Key::L, Key::A]
        .into_iter()
        .flat_map(|k| tap(k, Modifiers::NONE))
        .chain([egui::Event::Text("pla".into())])
        .collect();
    draw(&mut app, typed);
    draw(&mut app, vec![]);
    assert_eq!((app.favorites.show, app.favorites.show_history), tab);
    assert!(crate::main_menu::Menu::current(&ctx).is_none());
    draw(&mut app, tap(Key::Enter, Modifiers::NONE));
    let output = draw(&mut app, vec![]);
    assert!(!app.dock.finding());
    assert!(app.dock.is_folded(Pane::Playback));
    assert!(painted(&output, "Velocity").is_none());
    draw(&mut app, tap(Key::S, Modifiers::NONE));
    assert_eq!(app.selected_sequence, sequence.adjacent(true));
}

#[test]
fn ctrl_f6_twice_from_the_start_unfolds_the_group_it_folded() {
    let (ctx, mut fake) = started();
    keys(&ctx, &mut fake, Key::F6, Modifiers::CTRL);
    assert!(fake.dock.is_folded(Pane::Library));
    assert_eq!(fake.dock.focused(Host::Main), Some(Pane::Library));
    keys(&ctx, &mut fake, Key::F6, Modifiers::CTRL);
    assert!(!fake.dock.is_folded(Pane::Library));
    assert!(!fake.dock.is_folded(Pane::Playback));
}

use super::*;

mod float;
mod fold;
mod history_list;
mod kept_layouts;
mod language;
mod layout_file;
mod palette;
mod picker;
mod preset;

/// Stands in for the app: the routing pane draws its bypass row and takes B as the app does.
#[derive(Default)]
pub(super) struct Fake {
    pub(super) dock: Dock,
    pub(super) bypass_keys: usize,
}

impl Contents for Fake {
    fn dock(&mut self) -> &mut Dock {
        &mut self.dock
    }

    fn menu_keys(&mut self, ctx: &egui::Context) {
        crate::main_menu::keyboard(ctx, true);
    }

    fn dock_keys(&mut self, _: &egui::Context) -> bool {
        true
    }

    fn pane(&mut self, ui: &mut egui::Ui, pane: Pane) {
        match pane {
            Pane::Library => {
                let closed = self.dock.closed().to_vec();
                let can_pick = self.dock.can_pick_layout();
                let (mut asked, mut pick) = (None, None);
                Menu::Settings.button(ui, |ui| {
                    asked = reopen_items(ui, &closed);
                    pick = layout_items(ui, can_pick);
                });
                if let Some(pane) = asked {
                    self.dock.ask(pane);
                }
                if let Some(list) = pick {
                    self.dock.ask_pick_layout(list);
                }
                ui.label("Favorites");
            }
            Pane::Routing => {
                if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::B)) {
                    self.bypass_keys += 1;
                }
                ui.checkbox(&mut false, "Bypass effects");
            }
            Pane::Analysis => {
                Menu::Analysis.button(ui, |ui| {
                    ui.label("Show analysis labels (A)");
                });
                ui.label("scope");
            }
            Pane::Playback => {
                ui.label("Sequence");
            }
        }
    }
}

pub(super) fn frame(
    ctx: &egui::Context,
    fake: &mut Fake,
    events: Vec<egui::Event>,
) -> egui::FullOutput {
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1200.0, 800.0),
        )),
        events,
        ..Default::default()
    };
    crate::egui_frame::headless(ctx.run_ui(input, |ui| {
        crate::main_menu::keyboard(ui.ctx(), true);
        show(ui, fake);
    }))
}

/// Where `label` was painted, if it was.
pub(super) fn painted(output: &egui::FullOutput, label: &str) -> Option<egui::Rect> {
    output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text) if text.galley.job.text == label => {
                Some(text.galley.rect.translate(text.pos.to_vec2()))
            }
            _ => None,
        })
}

pub(super) fn click(ctx: &egui::Context, fake: &mut Fake, pos: egui::Pos2) -> egui::FullOutput {
    for pressed in [true, false] {
        frame(
            ctx,
            fake,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                },
            ],
        );
    }
    frame(ctx, fake, vec![])
}

pub(super) fn press(ctx: &egui::Context, fake: &mut Fake, key: egui::Key) -> egui::FullOutput {
    frame(ctx, fake, tap(key, egui::Modifiers::NONE));
    frame(ctx, fake, vec![])
}

/// A key pressed and released.
pub(super) fn tap(key: egui::Key, modifiers: egui::Modifiers) -> Vec<egui::Event> {
    let event = |pressed| egui::Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers,
    };
    vec![event(true), event(false)]
}

/// The app with its native library, without output, restore, scan or saving.
pub(super) fn native_app() -> (libloading::Library, crate::App) {
    let library = crate::native_library::load().unwrap();
    let mut app = crate::App::prepare();
    app.output = None;
    app.restore = None;
    app.restore_effect = Default::default();
    app.deferred_scan = false;
    app.config_path = Err("no saving in this test".into());
    (library, app)
}

/// One frame of the app's main window: its menus' keys, then the dock.
pub(super) fn draw_app(
    ctx: &egui::Context,
    app: &mut crate::App,
    events: Vec<egui::Event>,
) -> egui::FullOutput {
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1200.0, 800.0),
        )),
        events,
        ..Default::default()
    };
    crate::egui_frame::headless(ctx.run_ui(input, |ui| {
        crate::main_menu::keyboard(ui.ctx(), app.menu_keys_enabled(ui.ctx()));
        show(ui, app);
    }))
}

/// Where the close button of the tab titled `title` is: right of the title, as `egui_tiles`
/// lays it out (4 points of padding, 12 points wide).
fn close_button(output: &egui::FullOutput, title: &str) -> egui::Pos2 {
    let text = painted(output, title).unwrap_or_else(|| panic!("no tab {title}"));
    egui::pos2(text.right() + 4.0 + 6.0, text.center().y)
}

fn rect(dock: &Dock, pane: Pane) -> egui::Rect {
    let tiles = &dock.tree.tiles;
    tiles.rect(tiles.find_pane(&pane).unwrap()).unwrap()
}

#[test]
fn first_layout_has_playback_above_library_left_of_routing_over_analysis() {
    let ctx = egui::Context::default();
    let mut fake = Fake::default();
    frame(&ctx, &mut fake, vec![]);
    frame(&ctx, &mut fake, vec![]);
    for pane in Pane::ALL {
        assert!(fake.dock.has(pane), "{pane:?}");
    }
    let [playback, library, routing, analysis] = Pane::ALL.map(|p| rect(&fake.dock, p));
    assert!(
        playback.bottom() <= library.top(),
        "{playback:?} {library:?}"
    );
    assert!(playback.bottom() <= routing.top());
    assert!(library.right() <= routing.left(), "{library:?} {routing:?}");
    assert!(
        routing.bottom() <= analysis.top(),
        "{routing:?} {analysis:?}"
    );
    assert_eq!(routing.left(), analysis.left());
    assert!(library.width() > routing.width());
}

#[test]
fn closed_routing_comes_back_from_the_menu() {
    let ctx = egui::Context::default();
    let mut fake = Fake::default();
    frame(&ctx, &mut fake, vec![]);
    let output = frame(&ctx, &mut fake, vec![]);
    assert!(painted(&output, "Bypass effects").is_some());

    let output = click(&ctx, &mut fake, close_button(&output, "Routing"));
    assert!(!fake.dock.has(Pane::Routing));
    assert!(painted(&output, "Bypass effects").is_none());
    assert!(painted(&output, "Routing").is_none());

    let output = click(&ctx, &mut fake, crate::hamburger::painted_center(&output));
    let item = painted(&output, "Show Routing (T)").expect("menu lists the closed pane");
    assert!(painted(&output, "Show Analysis (A)").is_none());
    let output = click(&ctx, &mut fake, item.center());
    assert!(fake.dock.has(Pane::Routing));
    let output = if painted(&output, "Bypass effects").is_some() {
        output
    } else {
        frame(&ctx, &mut fake, vec![])
    };
    assert!(painted(&output, "Bypass effects").is_some());
    // Opened beside the library, to its right.
    assert!(rect(&fake.dock, Pane::Library).right() <= rect(&fake.dock, Pane::Routing).left());
}

#[test]
fn the_library_tab_has_no_close_button() {
    let ctx = egui::Context::default();
    let mut fake = Fake::default();
    frame(&ctx, &mut fake, vec![]);
    let output = frame(&ctx, &mut fake, vec![]);
    click(&ctx, &mut fake, close_button(&output, "Library"));
    assert!(fake.dock.has(Pane::Library));
    // The same click on a closable tab closes it.
    let output = frame(&ctx, &mut fake, vec![]);
    click(&ctx, &mut fake, close_button(&output, "Playback"));
    assert!(!fake.dock.has(Pane::Playback));
}

#[test]
fn keys_of_a_closed_pane_still_work() {
    let ctx = egui::Context::default();
    let mut fake = Fake::default();
    frame(&ctx, &mut fake, vec![]);
    press(&ctx, &mut fake, egui::Key::B);
    assert_eq!(fake.bypass_keys, 1);
    let output = frame(&ctx, &mut fake, vec![]);
    let output = click(&ctx, &mut fake, close_button(&output, "Routing"));
    assert!(!fake.dock.has(Pane::Routing));
    let output_after = press(&ctx, &mut fake, egui::Key::B);
    assert_eq!(fake.bypass_keys, 2);
    assert!(painted(&output, "Bypass effects").is_none());
    assert!(painted(&output_after, "Bypass effects").is_none());
}

#[test]
fn a_menu_key_opens_the_pane_holding_the_menu() {
    let ctx = egui::Context::default();
    let mut fake = Fake::default();
    frame(&ctx, &mut fake, vec![]);
    let output = frame(&ctx, &mut fake, vec![]);
    click(&ctx, &mut fake, close_button(&output, "Analysis"));
    assert!(!fake.dock.has(Pane::Analysis));
    let output = press(&ctx, &mut fake, egui::Key::A);
    assert!(fake.dock.has(Pane::Analysis));
    assert!(painted(&output, "Show analysis labels (A)").is_some());
}

#[test]
fn closed_panes_open_by_their_menu_keys() {
    let ctx = egui::Context::default();
    let mut fake = Fake::default();
    frame(&ctx, &mut fake, vec![]);
    let output = frame(&ctx, &mut fake, vec![]);
    click(&ctx, &mut fake, close_button(&output, "Playback"));
    assert!(!fake.dock.has(Pane::Playback));
    press(&ctx, &mut fake, egui::Key::D);
    press(&ctx, &mut fake, egui::Key::P);
    assert!(fake.dock.has(Pane::Playback));
    frame(&ctx, &mut fake, vec![]);
    // Opened beside the library, above it.
    assert!(rect(&fake.dock, Pane::Playback).bottom() <= rect(&fake.dock, Pane::Library).top());
}

#[test]
#[ignore = "creates native host/audio device; no installed plugins required"]
fn native_app_keys_of_closed_playback_still_work() {
    let (_library, mut app) = native_app();
    let ctx = egui::Context::default();
    let draw = |app: &mut crate::App, events| draw_app(&ctx, app, events);
    draw(&mut app, vec![]);
    let output = draw(&mut app, vec![]);
    assert!(painted(&output, "Velocity").is_some());
    let pos = close_button(&output, "Playback");
    for pressed in [true, false] {
        draw(
            &mut app,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                },
            ],
        );
    }
    let output = draw(&mut app, vec![]);
    assert!(!app.dock.has(Pane::Playback));
    assert!(painted(&output, "Velocity").is_none());
    let sequence = app.selected_sequence;
    let output = draw(&mut app, tap(egui::Key::S, egui::Modifiers::NONE));
    assert_eq!(app.selected_sequence, sequence.adjacent(true));
    assert!(painted(&output, "Velocity").is_none());
}

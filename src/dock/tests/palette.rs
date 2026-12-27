use super::*;
use crate::command_palette::{begin, end, main_commands};

/// One frame of the main window with the command palette around it, as `App::ui` draws it.
fn draw(ctx: &egui::Context, app: &mut crate::App, events: Vec<egui::Event>) -> egui::FullOutput {
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1200.0, 800.0),
        )),
        events,
        ..Default::default()
    };
    crate::egui_frame::headless(ctx.run_ui(input, |ui| {
        let palette = begin(ui.ctx(), main_commands(app), true);
        crate::main_menu::keyboard(ui.ctx(), app.menu_keys_enabled(ui.ctx()));
        show(ui, app);
        end(ui.ctx(), palette);
    }))
}

fn run(ctx: &egui::Context, app: &mut crate::App, query: &str) {
    let ctrl_shift = egui::Modifiers::CTRL | egui::Modifiers::SHIFT;
    draw(ctx, app, tap(egui::Key::P, ctrl_shift));
    draw(ctx, app, vec![]);
    draw(ctx, app, vec![egui::Event::Text(query.into())]);
    draw(ctx, app, tap(egui::Key::Enter, egui::Modifiers::NONE));
    draw(ctx, app, vec![]);
}

#[test]
#[ignore = "creates native host/audio device; no installed plugins required"]
fn the_palette_opens_closed_panes_and_sends_the_f6_keys() {
    let (_library, mut app) = native_app();
    let ctx = egui::Context::default();
    draw(&ctx, &mut app, vec![]);
    let output = draw(&ctx, &mut app, vec![]);
    let pos = close_button(&output, "Routing");
    for pressed in [true, false] {
        let click = egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        draw(&ctx, &mut app, vec![egui::Event::PointerMoved(pos), click]);
    }
    draw(&ctx, &mut app, vec![]);
    assert!(!app.dock.has(Pane::Routing));

    run(&ctx, &mut app, "show routing");
    assert!(app.dock.has(Pane::Routing));

    run(&ctx, &mut app, "unfold pane");
    assert!(app.dock.is_folded(Pane::Library));
    run(&ctx, &mut app, "unfold pane");
    assert!(!app.dock.is_folded(Pane::Library));

    run(&ctx, &mut app, "next pane");
    let next = app.dock.focused(Host::Main);
    assert!(next.is_some() && next != Some(Pane::Library));
    run(&ctx, &mut app, "previous pane");
    assert_eq!(app.dock.focused(Host::Main), Some(Pane::Library));

    run(&ctx, &mut app, "fold pane by name");
    assert!(app.dock.finding());
}

#[test]
#[ignore = "creates native host/audio device; no installed plugins required"]
fn the_palette_opens_the_list_of_layouts_and_its_row_chosen_is_shown_and_written() {
    let (_library, mut app) = native_app();
    let dir = super::layout_file::directory("palette-layout-history");
    app.dock.keep_layout_in(&dir);
    let ctx = egui::Context::default();
    draw(&ctx, &mut app, vec![]);
    let output = draw(&ctx, &mut app, vec![]);
    let pos = close_button(&output, "Routing");
    for pressed in [true, false] {
        let click = egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        draw(&ctx, &mut app, vec![egui::Event::PointerMoved(pos), click]);
    }
    draw(&ctx, &mut app, vec![]);
    assert!(!app.dock.has(Pane::Routing));

    run(&ctx, &mut app, "layout history");
    // ☰ asks for the list while the tree is out; it opens on the next frame.
    draw(&ctx, &mut app, vec![]);
    assert!(app.dock.picker.active());
    draw(
        &ctx,
        &mut app,
        tap(egui::Key::ArrowDown, egui::Modifiers::NONE),
    );
    draw(&ctx, &mut app, vec![]);
    assert!(app.dock.has(Pane::Routing), "the default layout is shown");
    draw(&ctx, &mut app, tap(egui::Key::Enter, egui::Modifiers::NONE));
    draw(&ctx, &mut app, vec![]);
    assert!(!app.dock.picker.active());
    assert_eq!(app.dock.text(), Dock::default().text());
    assert_eq!(
        super::layout_file::text(&dir),
        Dock::default().text(),
        "the row chosen is written"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
#[ignore = "creates native host/audio device; no installed plugins required"]
fn the_palette_opens_the_presets_and_the_one_chosen_is_shown_and_written() {
    let (_library, mut app) = native_app();
    let dir = super::layout_file::directory("palette-layout-presets");
    app.dock.keep_layout_in(&dir);
    let ctx = egui::Context::default();
    draw(&ctx, &mut app, vec![]);
    draw(&ctx, &mut app, vec![]);
    let before = app.dock.text();
    let presets = crate::dock::picker::preset::load().unwrap();
    let chosen = presets[1].read().unwrap().text();
    assert_ne!(before, chosen);

    run(&ctx, &mut app, "layout preset");
    // ☰ asks for the list while the tree is out; it opens on the next frame.
    draw(&ctx, &mut app, vec![]);
    assert!(app.dock.picker.active());
    for _ in 0..2 {
        let down = tap(egui::Key::ArrowDown, egui::Modifiers::NONE);
        draw(&ctx, &mut app, down);
        draw(&ctx, &mut app, vec![]);
    }
    assert_eq!(app.dock.text(), chosen, "{} is shown", presets[1].name);
    draw(&ctx, &mut app, tap(egui::Key::Enter, egui::Modifiers::NONE));
    draw(&ctx, &mut app, vec![]);
    assert!(!app.dock.picker.active());
    assert_eq!(app.dock.text(), chosen);
    assert_eq!(
        super::layout_file::text(&dir),
        chosen,
        "the preset is written"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

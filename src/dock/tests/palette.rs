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

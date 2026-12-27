use super::*;
use std::cell::{Cell, RefCell};

pub(super) fn right_click(
    ctx: &egui::Context,
    fake: &mut Fake,
    pos: egui::Pos2,
) -> egui::FullOutput {
    for pressed in [true, false] {
        frame(
            ctx,
            fake,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Secondary,
                    pressed,
                    modifiers: Default::default(),
                },
            ],
        );
    }
    frame(ctx, fake, vec![])
}

/// Floats analysis from its tab's menu in the main window.
fn float_analysis(ctx: &egui::Context, fake: &mut Fake) {
    frame(ctx, fake, vec![]);
    let output = frame(ctx, fake, vec![]);
    let tab = painted(&output, "Analysis").expect("analysis tab");
    let output = right_click(ctx, fake, tab.center());
    let item = painted(&output, "Float").expect("the tab's menu");
    click(ctx, fake, item.center());
    frame(ctx, fake, vec![]);
}

#[test]
fn analysis_floats_from_its_tab_menu_and_docks_back() {
    let ctx = egui::Context::default();
    let mut fake = Fake::default();
    float_analysis(&ctx, &mut fake);
    assert_eq!(fake.dock.floating_panes(), [Pane::Analysis]);
    assert!(fake.dock.tree.tiles.find_pane(&Pane::Analysis).is_none());
    let output = frame(&ctx, &mut fake, vec![]);
    let dock = painted(&output, "Dock").expect("the window's dock button");
    let scope = painted(&output, "scope").expect("analysis drawn in its window");
    assert!(dock.bottom() <= scope.top(), "{dock:?} {scope:?}");

    click(&ctx, &mut fake, dock.center());
    assert!(fake.dock.floating_panes().is_empty());
    assert_eq!(fake.dock.host_of(Pane::Analysis), Some(Host::Main));
    let output = frame(&ctx, &mut fake, vec![]);
    assert!(painted(&output, "Dock").is_none());
    assert!(painted(&output, "scope").is_some());
}

thread_local! {
    /// The OS window asks to close on its next frame.
    static CLOSING: Cell<bool> = const { Cell::new(false) };
    /// The OS windows' titles and last frames.
    static WINDOWS: RefCell<Vec<(String, egui::FullOutput)>> = const { RefCell::new(vec![]) };
    /// Input of the OS window's next frame.
    static TYPED: RefCell<Vec<egui::Event>> = const { RefCell::new(vec![]) };
}

/// Draws immediate viewports as eframe does, each as a frame of its own, where its builder
/// asks to be (the origin without a position).
pub(super) fn native_windows(ctx: &egui::Context) {
    ctx.set_embed_viewports(false);
    egui::Context::set_immediate_viewport_renderer(|ctx, mut viewport| {
        let id = viewport.ids.this;
        let mut input = egui::RawInput {
            viewport_id: id,
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(480.0, 360.0),
            )),
            events: TYPED.take(),
            ..Default::default()
        };
        let info = input.viewports.entry(id).or_default();
        info.parent = Some(egui::ViewportId::ROOT);
        let at = viewport.builder.position.unwrap_or_default();
        let size = (viewport.builder.inner_size).unwrap_or(egui::vec2(480.0, 360.0));
        info.outer_rect = Some(egui::Rect::from_min_size(at, size));
        info.inner_rect = Some(egui::Rect::from_min_size(at, size));
        if CLOSING.take() {
            info.events.push(egui::ViewportEvent::Close);
        }
        let output =
            crate::egui_frame::headless(ctx.run_ui(input, |ui| (viewport.viewport_ui_cb)(ui)));
        let title = viewport.builder.title.clone().unwrap_or_default();
        WINDOWS.with_borrow_mut(|w| w.push((title, output)));
    });
}

pub(super) fn last_window() -> (String, egui::FullOutput) {
    WINDOWS.with_borrow_mut(|w| w.pop().expect("an OS window drawn"))
}

#[test]
fn an_os_window_takes_its_menu_key_and_docks_back_when_closed() {
    let ctx = egui::Context::default();
    native_windows(&ctx);
    let mut fake = Fake::default();
    float_analysis(&ctx, &mut fake);
    assert_eq!(fake.dock.floating_panes(), [Pane::Analysis]);
    let output = frame(&ctx, &mut fake, vec![]);
    assert!(painted(&output, "scope").is_none());
    let (title, window) = last_window();
    assert_eq!(title, "Analysis");
    assert!(painted(&window, "scope").is_some());

    // A in the main window opens the menu where its button is.
    let output = press(&ctx, &mut fake, egui::Key::A);
    assert!(painted(&output, "Show analysis labels (A)").is_none());
    let (_, window) = last_window();
    assert!(painted(&window, "Show analysis labels (A)").is_some());
    // The main window's keys are not held by a menu it does not draw.
    press(&ctx, &mut fake, egui::Key::B);
    assert_eq!(fake.bypass_keys, 1);

    CLOSING.set(true);
    frame(&ctx, &mut fake, vec![]);
    assert!(fake.dock.floating_panes().is_empty());
    assert_eq!(fake.dock.host_of(Pane::Analysis), Some(Host::Main));
    WINDOWS.with_borrow_mut(Vec::clear);
    let output = frame(&ctx, &mut fake, vec![]);
    assert!(painted(&output, "scope").is_some());
    assert!(WINDOWS.with_borrow(Vec::is_empty));
}

fn key(key: egui::Key, pressed: bool) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }
}

#[test]
#[ignore = "creates native host/audio device; no installed plugins required"]
fn native_app_analysis_in_an_os_window_takes_its_menu_keys() {
    let (_library, mut app) = native_app();
    let ctx = egui::Context::default();
    native_windows(&ctx);
    let draw = |app: &mut crate::App, events| draw_app(&ctx, app, events);
    draw(&mut app, vec![]);
    draw(&mut app, vec![]);
    app.dock.floated = app.dock.tree.tiles.find_pane(&Pane::Analysis);
    draw(&mut app, vec![]);
    assert_eq!(app.dock.floating_panes(), [Pane::Analysis]);
    draw(&mut app, vec![]);
    let (title, window) = last_window();
    assert_eq!(title, "Analysis");
    let labels = painted(&window, "Audio analysis").is_some();

    // A in the main window opens the menu in the OS window, which then takes the menu's keys.
    draw(
        &mut app,
        vec![key(egui::Key::A, true), key(egui::Key::A, false)],
    );
    draw(&mut app, vec![]);
    let (_, window) = last_window();
    assert!(painted(&window, "Show analysis labels (A)").is_some());
    TYPED.set(vec![key(egui::Key::A, true), key(egui::Key::A, false)]);
    draw(&mut app, vec![]);
    draw(&mut app, vec![]);
    let (_, window) = last_window();
    assert!(painted(&window, "Show analysis labels (A)").is_none());
    assert_eq!(painted(&window, "Audio analysis").is_some(), !labels);
}

#[test]
fn f6_keys_of_an_os_window_fold_its_own_groups() {
    let ctx = egui::Context::default();
    native_windows(&ctx);
    let mut fake = Fake {
        dock: super::super::file::read(
            "[root]\nview = \"library\"\n\n\
             [[window]]\nrow = [{ view = \"routing\" }, { view = \"analysis\" }]\n",
        )
        .unwrap(),
        ..Fake::default()
    };
    frame(&ctx, &mut fake, vec![]);
    frame(&ctx, &mut fake, vec![]);
    let host = fake.dock.host_of(Pane::Routing).unwrap();
    assert_ne!(host, Host::Main);
    let ctrl_f6 = |fake: &mut Fake, modifiers| {
        TYPED.set(tap(egui::Key::F6, modifiers));
        frame(&ctx, fake, vec![]);
        frame(&ctx, fake, vec![]);
    };
    ctrl_f6(&mut fake, egui::Modifiers::CTRL);
    assert!(fake.dock.is_folded(Pane::Routing));
    assert!(!fake.dock.is_folded(Pane::Analysis));
    ctrl_f6(&mut fake, egui::Modifiers::NONE);
    assert_eq!(fake.dock.focused(host), Some(Pane::Analysis));
    // F6 of the main window does not reach it.
    frame(&ctx, &mut fake, tap(egui::Key::F6, egui::Modifiers::NONE));
    assert_eq!(fake.dock.focused(host), Some(Pane::Analysis));
    ctrl_f6(&mut fake, egui::Modifiers::CTRL);
    assert!(fake.dock.is_folded(Pane::Analysis));
}

use super::Command;
use crate::App;
use eframe::egui::Key;

pub(super) fn commands(app: &App) -> Vec<Command> {
    let selected = app.drum_browser.selected().is_some();
    let live = app.live_resident_kit();
    let kits = app.drum_browser.saved.focus == crate::drum_browser::Focus::Kits;
    let mut commands = if live {
        vec![Command::new(
            "drum-load",
            "drum kit load",
            "Space",
            &[Key::Space],
            selected && kits,
        )]
    } else {
        vec![
            Command::new(
                "drum-velocity",
                "drum velocity compare 強弱 比較",
                "V",
                &[Key::V],
                true,
            ),
            Command::new(
                "drum-preview",
                "drum kit note play",
                "Space",
                &[Key::Space],
                selected,
            ),
            Command::new("drum-stop", "drum stop", "P", &[Key::P], true),
        ]
    };
    commands.extend([
        Command::new("drum-filter", "drum filter", "/", &[Key::Slash], kits),
        Command::new(
            "close-drum-browser",
            "drum close",
            "Esc",
            &[Key::Escape],
            true,
        ),
        Command::new("keyboard-help", "help", "F1", &[Key::F1], true),
    ]);
    if app.resident_kit() && !live {
        commands.push(Command::new(
            "kit-confirm",
            "kit confirm",
            "Enter",
            &[Key::Enter],
            selected,
        ));
    }
    commands
}

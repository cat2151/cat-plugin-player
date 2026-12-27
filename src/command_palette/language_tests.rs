use super::*;
use crate::i18n::testing::{japanese, keys, no_english, painted_texts, translated};

const SCREENS: [Screen; 4] = [Screen::Main, Screen::Patch, Screen::Effect, Screen::Drum];

/// The ids passed to `Command::new` in the inventory files.
fn ids() -> Vec<String> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/command_palette");
    let pattern = regex::Regex::new(r#"Command::new\(\s*"([^"]+)""#).unwrap();
    let mut ids: Vec<_> = ["catalog.rs", "dock.rs", "drums.rs"]
        .iter()
        .flat_map(|file| {
            let source = std::fs::read_to_string(root.join(file)).unwrap();
            (pattern.captures_iter(&source))
                .map(|c| c[1].to_owned())
                .collect::<Vec<_>>()
        })
        .collect();
    ids.sort();
    ids.dedup();
    ids
}

/// Every command, spread over the four screens so each screen name is drawn too.
fn every_command() -> Vec<Command> {
    (ids().into_iter().enumerate())
        .map(|(index, id)| {
            let mut command = Command::new(id.leak(), "", "", &[], true);
            command.screen = SCREENS[index % SCREENS.len()];
            command
        })
        .collect()
}

fn draw(ctx: &egui::Context, commands: &[Command]) -> egui::FullOutput {
    crate::egui_frame::headless(ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1200.0, 3000.0),
            )),
            ..Default::default()
        },
        |ui| {
            let suspended = begin(ctx, commands.to_vec(), true);
            egui::CentralPanel::default().show(ui, |_| {});
            end(ctx, suspended);
        },
    ))
}

fn painted_palette(commands: impl Fn() -> Vec<Command>) -> egui::FullOutput {
    let ctx = egui::Context::default();
    save(
        &ctx,
        State {
            open: true,
            ..Default::default()
        },
    );
    let commands = commands();
    for _ in 0..3 {
        draw(&ctx, &commands);
    }
    draw(&ctx, &commands)
}

#[test]
fn every_command_has_a_name_and_every_name_a_command() {
    let mut used: Vec<_> = ids().iter().map(|id| name_key(id)).collect();
    used.extend(SCREENS.map(|screen| screen.key().to_owned()));
    used.sort();
    let mut catalog: Vec<_> = keys("palette_").into_iter().map(str::to_owned).collect();
    catalog.sort();
    assert_eq!(used, catalog);
}

#[test]
fn the_palette_shows_only_the_current_language() {
    let japanese_output = japanese(|| painted_palette(every_command));
    let painted = painted_texts(&japanese_output);
    let commands = every_command();
    for command in &commands {
        let expected = format!(
            "{}: {}",
            crate::i18n::every(command.screen.key())[1],
            command.names[1]
        );
        assert!(painted.contains(&expected), "{expected}");
    }
    no_english(&japanese_output, &["palette_"]);
    for (english, _) in translated("palette_") {
        let shown = |t: &&String| t.ends_with(&format!(": {english}"));
        assert!(!painted.iter().any(|t| shown(&t)), "{english}");
    }
    let english = painted_texts(&painted_palette(every_command));
    let rescan = (commands.iter())
        .find(|command| command.id == "rescan-plugins")
        .unwrap();
    let screen = crate::i18n::every(rescan.screen.key())[0];
    assert!(english.contains(&format!("{screen}: Rescan plugins...")));
    for (_, ja) in translated("palette_") {
        assert!(!english.iter().any(|t| t.contains(ja)), "{ja}");
    }
}

#[test]
fn both_languages_find_the_same_command_whatever_is_shown() {
    // No search words: only the names in the two catalogs can match.
    let routing = || Command::new("show-routing-pane", "", "D → T", &[Key::D, Key::T], true);
    let mut query = search::SearchQuery::default();
    for text in [
        "show routing",
        "ルーティングを表示",
        "Main ルーティング",
        "メイン routing",
    ] {
        query.update(text);
        assert!(routing().matches(&query), "{text}");
        assert!(japanese(|| routing().matches(&query)), "{text}");
    }
}

#[test]
fn history_ranks_the_same_in_both_languages() {
    let ranked = || {
        let commands: Vec<_> = ["random-patch", "next-velocity", "next-sequence"]
            .map(|id| Command::new(id, "", "", &[Key::A], true))
            .into();
        let mut history = history::History::default();
        history.record("", &commands[2].identity());
        history.record("n", &commands[1].identity());
        let mut state = State {
            history,
            query: "n".into(),
            ..Default::default()
        };
        state.search.update("n");
        filter(&commands, &state)
            .iter()
            .map(|c| (c.id, c.identity()))
            .collect::<Vec<_>>()
    };
    let english = ranked();
    assert_eq!(english[0].1, "Main/next-velocity");
    assert_eq!(japanese(ranked), english);
}

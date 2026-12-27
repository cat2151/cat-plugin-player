use super::*;
use crate::command_palette::{State, filter};

/// The labels of the commands found by `query`.
fn found(dock: &Dock, query: &str) -> Vec<String> {
    let commands = commands(dock);
    let mut state = State {
        query: query.into(),
        ..Default::default()
    };
    state.search.update(query);
    (filter(&commands, &state).into_iter())
        .map(Command::label)
        .collect()
}

#[test]
fn layout_finds_the_lists_of_layouts_only_while_the_layout_is_kept_in_a_file() {
    let dir = std::env::temp_dir().join(format!("cat-palette-layout-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let history = "Main: Layout history".to_owned();
    let presets = "Main: Layout presets".to_owned();
    let unkept = found(&Dock::default(), "layout");
    assert!(
        !unkept.contains(&history) && !unkept.contains(&presets),
        "{unkept:?}"
    );

    let mut dock = Dock::default();
    dock.keep_layout_in(&dir);
    let kept = found(&dock, "layout");
    assert!(
        kept.contains(&history) && kept.contains(&presets),
        "{kept:?}"
    );
    assert!(found(&dock, "レイアウト 履歴").contains(&history));
    assert!(found(&dock, "layout preset").contains(&presets));
    assert!(found(&dock, "プリセット").contains(&presets));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_presets_replay_d_then_l() {
    let presets = (commands(&Dock::default()).into_iter())
        .find(|command| command.id == "layout-presets")
        .expect("layout-presets");
    assert_eq!(presets.keys, vec![Key::D, Key::L]);
}

#[test]
fn the_list_of_layouts_is_named_in_japanese() {
    crate::i18n::testing::japanese(|| {
        let dir =
            std::env::temp_dir().join(format!("cat-palette-layout-ja-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut dock = Dock::default();
        dock.keep_layout_in(&dir);
        let found = found(&dock, "layout");
        for name in [": レイアウト履歴", ": レイアウトプリセット"] {
            assert!(
                found.iter().any(|label| label.ends_with(name)),
                "{name}: {found:?}"
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    });
}

//! The panes of the main window: opening a closed one from ☰, and the F6 keys of the groups.
use super::Command;
use crate::App;
use crate::dock::Pane;
use eframe::egui::{Key, Modifiers};

pub(super) fn commands(app: &App) -> Vec<Command> {
    let closed = app.dock.closed();
    let is_closed = |pane: Pane| closed.contains(&pane);
    vec![
        Command::new(
            "show-playback-pane",
            "Show Playback",
            "Playback を開く",
            "pane 再生欄 開く",
            "D → P",
            &[Key::D, Key::P],
            is_closed(Pane::Playback),
        ),
        Command::new(
            "show-routing-pane",
            "Show Routing",
            "Routing を開く",
            "pane エフェクト 開く",
            "D → T",
            &[Key::D, Key::T],
            is_closed(Pane::Routing),
        ),
        Command::new(
            "show-analysis-pane",
            "Show Analysis",
            "Analysis を開く",
            "pane 解析 波形 開く",
            "D → A",
            &[Key::D, Key::A],
            is_closed(Pane::Analysis),
        ),
        Command::new(
            "next-pane",
            "Next pane",
            "次の pane へ",
            "pane 移動 次 focus",
            "F6",
            &[Key::F6],
            true,
        ),
        Command::new(
            "previous-pane",
            "Previous pane",
            "前の pane へ",
            "pane 移動 前 focus",
            "Shift+F6",
            &[Key::F6],
            true,
        )
        .held(Modifiers::SHIFT),
        Command::new(
            "fold-pane",
            "Fold / unfold pane",
            "pane を折りたたむ・開く",
            "pane 折りたたみ 畳む",
            "Ctrl+F6",
            &[Key::F6],
            true,
        )
        .held(Modifiers::CTRL),
        Command::new(
            "find-pane-to-fold",
            "Fold pane by name",
            "折りたたむ pane を名前で選ぶ",
            "pane 折りたたみ 検索",
            "Ctrl+Shift+F6",
            &[Key::F6],
            true,
        )
        .held(Modifiers::CTRL | Modifiers::SHIFT),
    ]
}

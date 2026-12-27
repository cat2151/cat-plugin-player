//! The panes of the main window: opening a closed one from ☰, the F6 keys of the groups, and the
//! lists of layouts.
use super::Command;
use crate::dock::{Dock, Pane};
use eframe::egui::{Key, Modifiers};

#[cfg(test)]
mod tests;

pub(super) fn commands(dock: &Dock) -> Vec<Command> {
    let closed = dock.closed();
    let is_closed = |pane: Pane| closed.contains(&pane);
    vec![
        Command::new(
            "show-playback-pane",
            "pane 再生欄 開く",
            "D → P",
            &[Key::D, Key::P],
            is_closed(Pane::Playback),
        ),
        Command::new(
            "show-routing-pane",
            "pane エフェクト 開く",
            "D → T",
            &[Key::D, Key::T],
            is_closed(Pane::Routing),
        ),
        Command::new(
            "show-analysis-pane",
            "pane 解析 波形 開く",
            "D → A",
            &[Key::D, Key::A],
            is_closed(Pane::Analysis),
        ),
        Command::new(
            "layout-presets",
            "layout preset 配置 レイアウト プリセット",
            "D → L",
            &[Key::D, Key::L],
            dock.can_pick_layout(),
        ),
        Command::new(
            "layout-history",
            "layout history 配置 レイアウト 履歴",
            "D → H",
            &[Key::D, Key::H],
            dock.can_pick_layout(),
        ),
        Command::new("next-pane", "pane 移動 次 focus", "F6", &[Key::F6], true),
        Command::new(
            "previous-pane",
            "pane 移動 前 focus",
            "Shift+F6",
            &[Key::F6],
            true,
        )
        .held(Modifiers::SHIFT),
        Command::new(
            "fold-pane",
            "pane 折りたたみ 畳む",
            "Ctrl+F6",
            &[Key::F6],
            true,
        )
        .held(Modifiers::CTRL),
        Command::new(
            "find-pane-to-fold",
            "pane 折りたたみ 検索",
            "Ctrl+Shift+F6",
            &[Key::F6],
            true,
        )
        .held(Modifiers::CTRL | Modifiers::SHIFT),
    ]
}

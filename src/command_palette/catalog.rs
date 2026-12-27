//! Context-specific inventory; execution stays in the existing shortcut handlers.
use super::Command;
use crate::App;
use eframe::egui::Key;

pub(crate) fn main_commands(app: &App) -> Vec<Command> {
    let ready = !app.actions_busy();
    // Availability after navigating to Main; direct shortcuts keep their own input guard.
    let standalone = app.selection.is_none();
    let instrument = app.instrument_id().is_some();
    let mut commands = vec![
        Command::new(
            "browse-drums",
            "drum kit note preview",
            "G",
            &[Key::G],
            app.can_open_drums() && !app.drum_browser.open,
        ),
        Command::new(
            "browse-patches",
            "音色 一覧 楽器",
            "T",
            &[Key::T],
            !app.selecting_master() && !app.patch_browser.open,
        ),
        Command::new(
            "browse-effects",
            "エフェクト 一覧",
            "E / X",
            &[Key::E],
            !app.effect_browser.open,
        ),
        Command::new(
            "add-favorite",
            "お気に入り 追加",
            "F",
            &[Key::F],
            instrument,
        ),
        Command::new("filter-library", "検索 絞り込み", "/", &[Key::Slash], true),
        Command::new(
            "next-library-tab",
            "お気に入り 履歴 プラグイン Favorites History Plugins",
            "L",
            &[Key::L],
            true,
        ),
        Command::new(
            "bypass-effects",
            "エフェクト バイパス",
            "B",
            &[Key::B],
            ready && app.effect_id().is_some(),
        ),
        Command::new(
            "show-hide-instrument-ui",
            "楽器 表示 非表示",
            "U",
            &[Key::U],
            ready && instrument,
        ),
        Command::new(
            "show-hide-effect-ui",
            "エフェクト 表示 非表示",
            "O",
            &[Key::O],
            ready && app.effect_id().is_some(),
        ),
        Command::new(
            "reorder-favorites",
            "お気に入り 並べ替え",
            "D → O",
            &[Key::D, Key::O],
            app.favorites.show && !app.favorites.show_history,
        ),
        Command::new(
            "sort-favorites-by-plugin-name",
            "お気に入り プラグイン 名前 順",
            "D → N",
            &[Key::D, Key::N],
            app.can_sort_favorites(),
        ),
        Command::new(
            "prefer-clap-for-duplicate-plugins",
            "重複 プラグイン",
            "D → D",
            &[Key::D, Key::D],
            true,
        ),
        Command::new(
            "rescan-plugins",
            "プラグイン 再スキャン",
            "D → Y",
            &[Key::D, Key::Y],
            app.can_rescan(),
        ),
        Command::new(
            "rebuild-patch-catalog",
            "cmrt catalog rebuild カタログ 再構築",
            "D → R",
            &[Key::D, Key::R],
            app.can_rebuild_patch_catalog(),
        ),
        Command::new(
            "toggle-analysis-labels",
            "解析 ラベル",
            "A → A",
            &[Key::A, Key::A],
            true,
        ),
        Command::new(
            "next-scope-cycle-count",
            "波形 表示 周期数",
            "A → C",
            &[Key::A, Key::C],
            true,
        ),
        Command::new(
            "toggle-scope-trigger",
            "波形 トリガー",
            "A → Z",
            &[Key::A, Key::Z],
            true,
        ),
        Command::new(
            "toggle-scope-guides",
            "波形 赤 ガイド",
            "A → G",
            &[Key::A, Key::G],
            true,
        ),
        Command::new("keyboard-help", "ヘルプ 操作", "F1", &[Key::F1], true),
    ];
    commands.extend(super::dock::commands(&app.dock));
    if standalone {
        commands.extend([
            Command::new(
                "play-stop-sequence",
                "再生 停止",
                "Space",
                &[Key::Space],
                ready && app.main_playback_available(),
            ),
            Command::new("next-sequence", "シーケンス 次", "S", &[Key::S], ready),
            Command::new("next-velocity", "ベロシティ 次", "V", &[Key::V], ready),
            Command::new(
                "next-cc1-modulation",
                "モジュレーション 次",
                "W",
                &[Key::W],
                ready,
            ),
            Command::new("edit-mml-chord", "コード 入力 編集", "I", &[Key::I], ready),
            Command::new(
                "toggle-all-macro-sweeps",
                "マクロ 全部",
                "M",
                &[Key::M],
                ready && app.macro_lane.controls.targets.iter().any(Option::is_some),
            ),
            Command::new(
                "random-patch",
                "ランダム 音色",
                "R",
                &[Key::R],
                !app.selecting_master(),
            ),
        ]);
    }
    if app.drum_kit_active() {
        commands.retain(|command| {
            !matches!(
                command.id,
                "next-sequence"
                    | "next-velocity"
                    | "next-cc1-modulation"
                    | "edit-mml-chord"
                    | "toggle-all-macro-sweeps"
            )
        });
    }
    commands
}

pub(crate) fn patch_commands(browser: &crate::patch_browser::Browser) -> Vec<Command> {
    let ready = browser.snapshot.is_some();
    vec![
        Command::new(
            "random-patch",
            "ランダム 音色",
            "R",
            &[Key::R],
            ready && browser.error.is_none() && !browser.results.is_empty(),
        ),
        Command::new("search-patches", "検索 絞り込み", "/", &[Key::Slash], ready),
        Command::new(
            "instruments-solo-mute",
            "楽器 ソロ ミュート",
            "M",
            &[Key::M],
            ready,
        ),
        Command::new(
            "toggle-column-width",
            "列 幅",
            "W",
            &[Key::W],
            ready && browser.error.is_none(),
        ),
        Command::new(
            "previous-type",
            "前 タイプ",
            "[",
            &[Key::OpenBracket],
            ready && browser.error.is_none(),
        ),
        Command::new(
            "next-type",
            "次 タイプ",
            "]",
            &[Key::CloseBracket],
            ready && browser.error.is_none(),
        ),
        Command::new(
            "load-selected-heavy-patch",
            "重い 音色 ロード",
            "Space",
            &[Key::Space],
            ready
                && browser
                    .requests
                    .selected
                    .as_ref()
                    .is_some_and(|ticket| ticket.candidate.measurement.is_heavy_offline_load()),
        ),
        Command::new("add-favorite", "お気に入り 追加", "F", &[Key::F], ready),
        Command::new(
            "close-patch-browser",
            "音色 一覧 閉じる",
            "Enter",
            &[Key::Enter],
            ready,
        ),
        Command::new("keyboard-help", "ヘルプ 操作", "F1", &[Key::F1], true),
    ]
}

pub(crate) fn effect_commands(browser: &crate::effect_browser::EffectBrowser) -> Vec<Command> {
    vec![
        Command::new(
            "random-effect",
            "ランダム エフェクト",
            "R",
            &[Key::R],
            browser.error.is_none() && !browser.results.is_empty(),
        ),
        Command::new(
            "search-effects",
            "検索 絞り込み",
            "/",
            &[Key::Slash],
            !browser.candidates.is_empty(),
        ),
        Command::new(
            "toggle-column-width",
            "列 幅",
            "W",
            &[Key::W],
            !browser.candidates.is_empty(),
        ),
        Command::new(
            "add-favorite",
            "お気に入り 追加",
            "F",
            &[Key::F],
            browser.target.is_some(),
        ),
        Command::new(
            "close-effect-browser",
            "エフェクト 一覧 閉じる",
            "Enter",
            &[Key::Enter],
            true,
        ),
        Command::new("keyboard-help", "ヘルプ 操作", "F1", &[Key::F1], true),
    ]
}

use super::*;
use crate::i18n::testing::{self, japanese};

fn row(kind: PluginKind, bypassed: bool, last: Option<(bool, &str)>) -> Row<'_> {
    Row {
        id: 1,
        kind,
        label: "Synth",
        bypassed,
        last,
        ui_visible: false,
        busy: false,
        restoring: false,
        can_favorite: true,
    }
}

/// The second frame: the drag preview, an `Area`, is sized on the first one unseen.
fn draw(rows: &[Row]) -> egui::FullOutput {
    let ctx = egui::Context::default();
    let input = || egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(600.0, 600.0),
        )),
        ..Default::default()
    };
    let frame = || {
        crate::egui_frame::headless(ctx.run_ui(input(), |ui| {
            header(ui, "Synth -> Output", Some(false));
            for row in rows {
                show(ui, row, |_| {});
            }
            drag_preview(ui.ctx(), egui::pos2(10.0, 10.0), "Delay");
        }))
    };
    frame();
    frame()
}

fn rows() -> [Row<'static>; 2] {
    [
        row(PluginKind::Instrument, false, Some((true, "Warm"))),
        row(PluginKind::Effect, true, Some((false, "Wide"))),
    ]
}

#[test]
fn the_rows_are_in_japanese() {
    japanese(|| {
        let output = draw(&rows());
        let painted = testing::painted_texts(&output);
        for text in [
            "エフェクトをバイパス",
            "楽器: Synth",
            "エフェクト: Synth（バイパス中）",
            "前回のお気に入り: Warm",
            "前回の履歴: Wide",
            "★ お気に入りに追加",
            "UI を表示",
            "外す",
            "移動中: Delay",
        ] {
            assert!(painted.iter().any(|p| p == text), "{text}: {painted:?}");
        }
        testing::no_english(&output, &["routing_", "kind_"]);
    });
}

#[test]
fn the_rows_keep_their_english_text() {
    let painted = testing::painted_texts(&draw(&rows()));
    for text in [
        "Bypass effects",
        "Instrument: Synth",
        "Effect: Synth (Bypassed)",
        "Last favorite: Warm",
        "Last history: Wide",
        "★ Add favorite",
        "Show UI",
        "Remove",
        "Dragging: Delay",
    ] {
        assert!(painted.iter().any(|p| p == text), "{text}: {painted:?}");
    }
}

/// The favorites pane tells the user to press this button by its name.
#[test]
fn the_empty_favorites_hint_names_the_add_button() {
    let check = || {
        let button = t("routing_add_favorite").trim_start_matches("★ ");
        assert!(t("library_no_favorites").contains(button), "{button}");
    };
    check();
    japanese(check);
}

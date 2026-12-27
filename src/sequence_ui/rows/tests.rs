use super::*;
use crate::i18n::testing::{self, japanese};

fn draw(controls: &Controls) -> egui::FullOutput {
    let transport = Transport::stopped();
    let mut rows = Rows {
        ready: true,
        phrase: None,
        sounding: [0; 2],
        transport: &transport,
        next_sequence: false,
        next_velocity: false,
        controls,
        sweep_limited: false,
        values: Default::default(),
        selected: SequencePattern::Steps,
        velocity: SequenceVelocity::V100,
        modulation: None,
        macros: [None; MACROS],
        dragging: false,
        dropped: false,
        open_mml: false,
        toggle_playback: false,
    };
    let ctx = egui::Context::default();
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(900.0, 400.0),
        )),
        ..Default::default()
    };
    crate::egui_frame::headless(ctx.run_ui(input, |ui| show(ui, &mut rows)))
}

fn macro_row() -> Controls {
    let mut controls = Controls::default();
    controls.targets[0] = Some(MacroTarget::Cc(41));
    controls.labels[0] = "Macro 1";
    controls
}

#[test]
fn the_rows_are_in_japanese() {
    japanese(|| {
        let output = draw(&macro_row());
        let painted = testing::painted_texts(&output);
        for text in [
            "シーケンス",
            "コード",
            "4音",
            "再生",
            "ベロシティ",
            "CC1 モジュレーション",
        ] {
            assert!(painted.iter().any(|p| p == text), "{text}: {painted:?}");
        }
        assert!(painted.iter().any(|p| p == "CC41 Macro 1"), "{painted:?}");
        testing::no_english(&output, &["sequence_", "playback_"]);
    });
}

#[test]
fn the_rows_keep_their_english_text() {
    let painted = testing::painted_texts(&draw(&macro_row()));
    for text in [
        "Sequence",
        "Chord",
        "4 notes",
        "Play",
        "Velocity",
        "CC1 modulation",
    ] {
        assert!(painted.iter().any(|p| p == text), "{text}: {painted:?}");
    }
}

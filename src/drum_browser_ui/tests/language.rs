use super::super::{feedback::Feedback, rows::KitState, view};
use super::*;
use crate::i18n::{
    t,
    testing::{japanese, no_english, painted_texts},
};

/// One kit per Status.
fn browser() -> crate::drum_browser::Browser {
    let mut browser = crate::drum_browser::Browser::default();
    browser.kits = (0..KitState::ALL.len())
        .map(|n| crate::drum_browser::tests::candidate(&format!("kit{n}")))
        .collect();
    browser.filter();
    browser
}

fn state(candidate: &crate::patch_catalog::Candidate) -> KitState {
    let n: usize = candidate.plugin_id["kit".len()..].parse().unwrap();
    KitState::ALL[n]
}

fn draw(browser: &mut crate::drum_browser::Browser, feedback: Feedback) -> egui::FullOutput {
    let ctx = egui::Context::default();
    let notice = t("drum_catalog_missing");
    let view = view::View {
        choose: true,
        feedback: Some(feedback),
        playing: None,
        notice: Some(notice),
        status: "",
        state: &state,
    };
    let input = || egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1400.0, 900.0),
        )),
        ..Default::default()
    };
    let _ = crate::egui_frame::headless(ctx.run_ui(input(), |ui| {
        view::show(ui, browser, &view);
    }));
    crate::egui_frame::headless(ctx.run_ui(input(), |ui| {
        view::show(ui, browser, &view);
    }))
}

fn assert_painted(output: &egui::FullOutput, texts: &[&str]) {
    let all = painted_texts(output);
    for text in texts {
        assert!(all.iter().any(|t| t == text), "{text} not in {all:?}");
    }
    no_english(output, &["drum_"]);
}

#[test]
fn the_drum_browser_is_in_japanese() {
    japanese(|| {
        let mut browser = browser();
        let output = draw(&mut browser, Feedback::Stopped);
        assert_painted(
            &output,
            &[
                "Enter · 決定",
                "Esc · キャンセル",
                "停止中",
                "キット 5 件",
                "▶ キット",
                "ノート",
                "プラグイン",
                "キット / SFZ",
                "場所",
                "ノート数",
                "サンプル",
                "状態",
                "未インストール",
                "読み込み中...",
                "読み込み済み",
                "Space: 読み込む",
                "読み込み可",
                "不明",
                "番号",
                "音名",
                "名前",
                "ワンショット",
                "名前不明",
                "ワンショットでない",
                "ドラムキット一覧が無い: 兄弟 app の catalog cache が見つからない。",
            ],
        );

        browser.saved.focus = Focus::Notes;
        let output = draw(&mut browser, Feedback::Finished);
        assert_painted(&output, &["キット", "▶ ノート", "試聴終了"]);
        let output = draw(&mut browser, Feedback::Heavy);
        assert_painted(
            &output,
            &["このキットは Space で読み込む（10 秒以上かかることがある）"],
        );
        let output = draw(
            &mut browser,
            Feedback::Loading {
                kit: "Same kit".into(),
                elapsed: 0.0,
            },
        );
        assert_painted(&output, &["読み込み中  Same kit"]);
        let output = draw(
            &mut browser,
            Feedback::Preview {
                note: 36,
                velocity: 80,
                name: "Kick".into(),
            },
        );
        assert_painted(&output, &["試聴", "C2", "ノート 36", "Vel 80", "Kick"]);
    });
}

#[test]
fn the_note_pane_messages_are_in_japanese() {
    japanese(|| {
        let mut empty = crate::drum_browser::Browser::default();
        let output = draw(&mut empty, Feedback::Stopped);
        assert_painted(&output, &["キット 0 件", "キット未選択"]);

        let mut browser = browser();
        browser.kits.iter_mut().for_each(|kit| {
            kit.measurement.drum_kit_notes = None;
            kit.path = "X:/kits/kit.floe-preset".into();
        });
        let output = draw(&mut browser, Feedback::Stopped);
        assert_painted(&output, &["ノートの割り当て不明"]);

        browser.kits.iter_mut().for_each(|kit| {
            kit.measurement.drum_kit_notes = Some(vec![]);
        });
        let output = draw(&mut browser, Feedback::Stopped);
        assert_painted(&output, &["割り当てたノートなし"]);
    });
}

#[test]
fn the_english_drum_browser_keeps_its_words() {
    let mut browser = browser();
    let output = draw(&mut browser, Feedback::Stopped);
    let all = painted_texts(&output);
    for text in [
        "Enter · Select",
        "Stopped",
        "5 kits",
        "▶ Kits",
        "Notes",
        "Plugin",
        "Status",
        "unavailable",
        "Space: load",
        "unknown",
        "One-shot",
        "Unnamed",
        "not one-shot",
    ] {
        assert!(all.iter().any(|t| t == text), "{text} not in {all:?}");
    }
    assert!(
        !all.iter()
            .any(|t| t.chars().any(|c| ('\u{3040}'..='\u{30ff}').contains(&c)))
    );
}

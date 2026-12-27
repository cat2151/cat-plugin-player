use super::*;
use crate::i18n::testing::{japanese, no_english, painted_texts};

fn assert_painted(output: &egui::FullOutput, texts: &[&str]) {
    let all = painted_texts(output);
    for text in texts {
        assert!(all.iter().any(|t| t == text), "{text} not in {all:?}");
    }
    no_english(output, &["effect_", "patch_"]);
}

fn frame_with_view(
    browser: &mut EffectBrowser,
    ctx: &egui::Context,
    loading: bool,
) -> egui::FullOutput {
    let view = View {
        slots: vec![(10, "Surge [CLAP]".into())],
        taken: vec![],
        loading,
        busy: false,
        status: &Default::default(),
        success: None,
    };
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(900.0, 700.0),
        )),
        ..Default::default()
    };
    crate::egui_frame::headless(ctx.run_ui(input, |ui| browser.show(ui, &view)))
}

#[test]
fn the_browser_and_its_overlay_are_in_japanese() {
    japanese(|| {
        let ctx = egui::Context::default();
        let mut browser = browser();
        frame(&mut browser, &ctx, vec![]);
        let output = frame(&mut browser, &ctx, vec![]);
        assert_painted(
            &output,
            &[
                "カテゴリ",
                "種類",
                "エフェクト",
                "エフェクト（4 件）",
                "エフェクトを追加",
                "ソロ/ミュート",
                "ランダム",
                "検索: hall -plate / surge",
            ],
        );

        browser.target = Some(10);
        let output = frame(&mut browser, &ctx, vec![]);
        assert_painted(&output, &["1 番を置き換え: Surge [CLAP]"]);

        // A modal is measured in its first frame and painted from the second.
        browser.solo_draft = Some(browser.query.clone());
        frame(&mut browser, &ctx, vec![]);
        let output = frame(&mut browser, &ctx, vec![]);
        assert_painted(
            &output,
            &[
                "エフェクト: ソロ / ミュート",
                "選択中のものをもう一度押すと元に戻る。OK (Enter) でまとめて反映。",
                "ソロ",
                "ミュート",
            ],
        );
        browser.solo_draft = None;

        browser.query = "nothing-matches".into();
        browser.filter(true);
        frame(&mut browser, &ctx, vec![]);
        let output = frame(&mut browser, &ctx, vec![]);
        assert_painted(
            &output,
            &[
                "エフェクト（0 件）",
                "該当なし。検索語かカテゴリ・種類を変える。",
            ],
        );
    });
}

#[test]
fn the_loading_and_empty_catalogs_are_in_japanese() {
    japanese(|| {
        let ctx = egui::Context::default();
        let mut browser = browser();
        let output = frame_with_view(&mut browser, &ctx, true);
        assert_painted(&output, &["エフェクト一覧を準備中..."]);

        let mut empty = EffectBrowser::default();
        empty.open_window(&[]);
        let output = frame_with_view(&mut empty, &ctx, false);
        assert_painted(&output, &["CLAP エフェクトのプリセットが見つからない。"]);
    });
}

#[test]
fn the_japanese_toolbar_buttons_fit_their_text() {
    japanese(|| {
        let ctx = egui::Context::default();
        crate::japanese_font::add(&ctx);
        let mut browser = browser();
        frame(&mut browser, &ctx, vec![]);
        let output = frame(&mut browser, &ctx, vec![]);
        let rects = ctx.data(|data| {
            data.get_temp::<[egui::Rect; 3]>(egui::Id::unique("effect_browser_toolbar"))
                .unwrap()
        });
        for (rect, text) in [(rects[1], "ソロ/ミュート"), (rects[2], "ランダム")] {
            let galley = (output.shapes.iter())
                .find_map(|c| match &c.shape {
                    egui::Shape::Text(t) if t.galley.text() == text => Some(t.galley.size().x),
                    _ => None,
                })
                .unwrap();
            assert!(
                galley <= rect.width(),
                "{text}: {galley} > {}",
                rect.width()
            );
        }
    });
}

use super::*;
use crate::i18n::testing::{japanese, no_english, painted_texts};

fn painted(output: &egui::FullOutput, text: &str) -> bool {
    painted_texts(output).iter().any(|t| t == text)
}

fn assert_painted(output: &egui::FullOutput, texts: &[&str]) {
    let all = painted_texts(output);
    for text in texts {
        assert!(all.iter().any(|t| t == text), "{text} not in {all:?}");
    }
    no_english(output, &["patch_"]);
}

#[test]
fn the_browser_and_its_overlays_are_in_japanese() {
    japanese(|| {
        let ctx = egui::Context::default();
        let mut browser = browser();
        frame(&mut browser, &ctx, vec![]);
        let output = frame(&mut browser, &ctx, vec![]);
        assert_painted(
            &output,
            &[
                "役割",
                "種類",
                "音色",
                "音色（2 件）",
                "ソロ/ミュート",
                "ランダム",
            ],
        );
        assert!(painted(&output, "検索: pad -bright / plugin:floe"));

        // The heavy patch is selected but not applied: the footer says so.
        frame(&mut browser, &ctx, vec![key(Key::ArrowDown)]);
        frame(&mut browser, &ctx, vec![key(Key::ArrowRight)]);
        let output = frame(&mut browser, &ctx, vec![]);
        assert_painted(
            &output,
            &[
                "未反映: Beta — Heavy。再生中: 今の楽器の状態",
                "Space: 重い音色を読み込む",
            ],
        );

        // A modal is measured in its first frame and painted from the second.
        frame(&mut browser, &ctx, vec![key(Key::Space)]);
        frame(&mut browser, &ctx, vec![]);
        let output = frame(&mut browser, &ctx, vec![]);
        assert_painted(
            &output,
            &[
                "重い音色の読み込み",
                "サイズ: サンプル 64.0 MB",
                "ENTER : ロードして演奏する",
                "ESC : 演奏しない",
            ],
        );
        frame(&mut browser, &ctx, vec![key(Key::Escape)]);

        browser.solo_draft = Some(browser.query.clone());
        frame(&mut browser, &ctx, vec![]);
        let output = frame(&mut browser, &ctx, vec![]);
        assert_painted(&output, &["楽器: ソロ / ミュート", "ソロ", "ミュート"]);
        browser.solo_draft = None;

        browser.condition_menu = true;
        frame(&mut browser, &ctx, vec![]);
        let output = frame(&mut browser, &ctx, vec![]);
        assert_painted(&output, &["保存した条件", "条件を役割に保存"]);
        browser.condition_menu = false;

        browser.query = "nothing-matches".into();
        browser.filter(true);
        frame(&mut browser, &ctx, vec![]);
        let output = frame(&mut browser, &ctx, vec![]);
        assert_painted(
            &output,
            &["音色（0 件）", "該当なし。検索語か役割・種類を変える。"],
        );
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
            data.get_temp::<[egui::Rect; 4]>(egui::Id::unique("browser_toolbar"))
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

#[test]
fn the_main_window_overlay_and_catalog_notice_are_in_japanese() {
    japanese(|| {
        let mut browser = browser();
        browser.open = false;
        browser.query = "plugin:alpha".into();
        browser.filter(false);
        let ctx = egui::Context::default();
        assert_eq!(browser.begin_main_random(&ctx), None);
        let output = crate::egui_frame::headless(ctx.run_pass(egui::RawInput::default(), |ctx| {
            browser.show_main_random_overlay(ctx);
        }));
        assert_eq!(
            painted_texts(&output),
            ["音色を切り替え中...", "Alpha — Bass\nサイズ: 未計測"]
        );
        assert_eq!(
            crate::patch_catalog::Catalog::default().notice(),
            Some("音が出たあとに catalog を読み込みます。")
        );
        assert_eq!(sample_size(Some(2_500_000_000)), "サイズ: サンプル 2.5 GB");
    });
}

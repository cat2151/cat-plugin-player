//! The window's frame in Japanese: tabs, ☰, the finder, floating, and the font.
use super::{float::right_click, *};
use crate::i18n::testing::{self, japanese};
use egui::{Key, Modifiers};

/// The flag `shared/japanese_font.rs` sets once the font is asked for.
fn font_requested(ctx: &egui::Context) -> bool {
    let id = egui::Id::unique("japanese_font_requested");
    ctx.data(|d| d.get_temp::<bool>(id)).unwrap_or(false)
}

fn font_file_exists() -> bool {
    let windows = std::env::var_os("WINDIR").unwrap_or_else(|| "C:/Windows".into());
    let fonts = std::path::Path::new(&windows).join("Fonts");
    ["meiryo.ttc", "msgothic.ttc"]
        .iter()
        .any(|f| fonts.join(f).is_file())
}

fn no_english(output: &egui::FullOutput) {
    testing::no_english(output, &["dock_", "pane_", "menu_"]);
}

#[test]
fn english_loads_no_japanese_font() {
    let ctx = egui::Context::default();
    let mut fake = Fake::default();
    frame(&ctx, &mut fake, vec![]);
    frame(&ctx, &mut fake, vec![]);
    assert!(!font_requested(&ctx));
}

#[test]
fn the_main_window_frame_is_in_japanese() {
    japanese(|| {
        let ctx = egui::Context::default();
        let mut fake = Fake::default();
        frame(&ctx, &mut fake, vec![]);
        assert!(font_requested(&ctx));
        let output = frame(&ctx, &mut fake, vec![]);
        if font_file_exists() {
            let font = egui::FontId::proportional(14.0);
            assert!(ctx.fonts_mut(|f| f.has_glyph(&font, '再')));
        }
        for title in ["再生", "ライブラリ", "ルーティング", "解析"] {
            assert!(painted(&output, title).is_some(), "{title}");
        }
        no_english(&output);

        let output = click(&ctx, &mut fake, close_button(&output, "ルーティング"));
        let output = click(&ctx, &mut fake, crate::hamburger::painted_center(&output));
        let item = painted(&output, "ルーティングを表示 (T)").expect("☰ lists the closed pane");
        no_english(&output);
        click(&ctx, &mut fake, item.center());
        assert!(fake.dock.has(Pane::Routing));
    });
}

#[test]
fn the_finder_finds_panes_by_their_japanese_names() {
    japanese(|| {
        let ctx = egui::Context::default();
        let mut fake = Fake::default();
        frame(&ctx, &mut fake, vec![]);
        frame(&ctx, &mut fake, vec![]);
        frame(
            &ctx,
            &mut fake,
            tap(Key::F6, Modifiers::CTRL | Modifiers::SHIFT),
        );
        let output = frame(&ctx, &mut fake, vec![]);
        assert!(painted(&output, "畳む").is_some(), "the finder's hint");
        no_english(&output);
        frame(&ctx, &mut fake, vec![egui::Event::Text("ルーティ".into())]);
        frame(&ctx, &mut fake, tap(Key::Enter, Modifiers::NONE));
        assert!(fake.dock.is_folded(Pane::Routing));
        assert!(!fake.dock.is_folded(Pane::Library));
    });
}

#[test]
fn a_floated_pane_docks_back_by_its_japanese_button() {
    japanese(|| {
        let ctx = egui::Context::default();
        let mut fake = Fake::default();
        frame(&ctx, &mut fake, vec![]);
        let output = frame(&ctx, &mut fake, vec![]);
        let tab = painted(&output, "解析").expect("analysis tab");
        let output = right_click(&ctx, &mut fake, tab.center());
        let item = painted(&output, "別窓").expect("the tab's menu");
        click(&ctx, &mut fake, item.center());
        let output = frame(&ctx, &mut fake, vec![]);
        assert_eq!(fake.dock.floating_panes(), [Pane::Analysis]);
        let dock = painted(&output, "戻す").expect("the window's dock button");
        no_english(&output);
        click(&ctx, &mut fake, dock.center());
        assert!(fake.dock.floating_panes().is_empty());
    });
}

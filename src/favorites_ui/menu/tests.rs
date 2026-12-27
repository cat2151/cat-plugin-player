//! The Library pane's tabs, ☰ menu, dialogs and the browser-only toolbar in each language.
use super::*;
use crate::i18n::testing::{japanese, no_english, painted_texts};

const PREFIXES: &[&str] = &["library_", "kind_", "selection_"];

fn run(
    ctx: &egui::Context,
    events: Vec<egui::Event>,
    draw: impl FnMut(&mut egui::Ui),
) -> egui::FullOutput {
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(900.0, 600.0),
        )),
        events,
        ..Default::default()
    };
    let mut draw = draw;
    crate::egui_frame::headless(ctx.run_ui(input, |ui| draw(ui)))
}

fn press_at(pos: egui::Pos2, pressed: bool) -> Vec<egui::Event> {
    vec![
        egui::Event::PointerMoved(pos),
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        },
    ]
}

fn center(output: &egui::FullOutput, label: &str) -> egui::Pos2 {
    (output.shapes.iter())
        .find_map(|c| match &c.shape {
            egui::Shape::Text(t) if t.galley.job.text == label => {
                Some(t.pos + t.galley.size() / 2.0)
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("{label} not painted"))
}

fn has(output: &egui::FullOutput, label: &str) -> bool {
    painted_texts(output).iter().any(|t| t == label)
}

/// Draws the header as `library_panel` does; `rescan` remembers any frame's request.
struct Header {
    favorites: Favorites,
    reorder: bool,
    rescan: bool,
}

impl Header {
    fn new() -> Self {
        let favorites = Favorites {
            show: true,
            ..Default::default()
        };
        Self {
            favorites,
            reorder: false,
            rescan: false,
        }
    }

    fn frame(&mut self, ctx: &egui::Context, events: Vec<egui::Event>) -> egui::FullOutput {
        run(ctx, events, |ui| {
            ui.horizontal(|ui| {
                tabs(ui, &mut self.favorites);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let asked = settings(
                        ui,
                        Settings {
                            favorites_tab: true,
                            can_sort: true,
                            can_rescan: true,
                            can_rebuild: true,
                            prefer_clap: true,
                            reorder_mode: &mut self.reorder,
                            closed: &[],
                            can_pick_layout: true,
                        },
                    );
                    self.rescan |= asked.rescan;
                });
            });
        })
    }

    fn click(&mut self, ctx: &egui::Context, pos: egui::Pos2) -> egui::FullOutput {
        self.frame(ctx, press_at(pos, true));
        self.frame(ctx, press_at(pos, false));
        self.frame(ctx, vec![])
    }
}

fn open_menu(header: &mut Header, ctx: &egui::Context) -> egui::FullOutput {
    header.frame(ctx, vec![]);
    let output = header.frame(ctx, vec![]);
    header.click(ctx, crate::hamburger::painted_center(&output))
}

#[test]
fn english_tabs_and_menu_keep_their_words() {
    let ctx = egui::Context::default();
    let mut header = Header::new();
    let output = open_menu(&mut header, &ctx);
    for label in [
        "Favorites",
        "History",
        "Plugins",
        "Reorder favorites (O)",
        "Layout history (H)",
    ] {
        assert!(has(&output, label), "{label}");
    }
}

#[test]
fn tabs_and_menu_are_in_japanese() {
    japanese(|| {
        let ctx = egui::Context::default();
        let mut header = Header::new();
        let output = open_menu(&mut header, &ctx);
        for label in [
            "お気に入り",
            "履歴",
            "プラグイン",
            "設定",
            "お気に入りの並べ替え (O)",
            "plugin 名順に並べる (N)",
            "重複 plugin は CLAP だけ (D)",
            "plugin 再スキャン... (Y)",
            "patch catalog 再構築 (R)",
            "レイアウト履歴 (H)",
        ] {
            assert!(has(&output, label), "{label}");
        }
        no_english(&output, PREFIXES);

        let rescan = center(&output, "plugin 再スキャン... (Y)");
        header.click(&ctx, rescan);
        assert!(header.rescan, "the Japanese item asks for a rescan");
        let output = header.frame(&ctx, vec![]);
        header.click(&ctx, center(&output, "履歴"));
        assert!(header.favorites.show && header.favorites.show_history);
        header.click(&ctx, center(&output, "プラグイン"));
        assert!(!header.favorites.show);
    });
}

#[test]
fn the_rescan_dialog_is_in_japanese_and_cancels() {
    japanese(|| {
        let ctx = egui::Context::default();
        let mut answer = None;
        run(&ctx, vec![], |ui| answer = rescan_dialog(ui.ctx(), true));
        let output = run(&ctx, vec![], |ui| answer = rescan_dialog(ui.ctx(), true));
        for label in ["plugin を再スキャンする？", "キャンセル", "再スキャン"] {
            assert!(has(&output, label), "{label}");
        }
        no_english(&output, PREFIXES);
        assert_eq!(answer, None);
        let cancel = center(&output, "キャンセル");
        for pressed in [true, false] {
            run(&ctx, press_at(cancel, pressed), |ui| {
                answer = answer.or(rescan_dialog(ui.ctx(), true));
            });
        }
        assert_eq!(answer, Some(false));
    });
}

#[test]
fn the_rename_dialog_is_in_japanese_and_saves() {
    japanese(|| {
        let ctx = egui::Context::default();
        let mut name = "Pad".to_owned();
        let mut outcome = Rename::Editing;
        run(&ctx, vec![], |ui| {
            outcome = rename_dialog(ui.ctx(), &mut name)
        });
        let output = run(&ctx, vec![], |ui| {
            outcome = rename_dialog(ui.ctx(), &mut name)
        });
        for label in ["お気に入りの名前を変更", "保存", "キャンセル"] {
            assert!(has(&output, label), "{label}");
        }
        no_english(&output, PREFIXES);
        assert_eq!(outcome, Rename::Editing);
        let save = center(&output, "保存");
        let mut saved = false;
        for pressed in [true, false] {
            run(&ctx, press_at(save, pressed), |ui| {
                saved |= rename_dialog(ui.ctx(), &mut name) == Rename::Save;
            });
        }
        assert!(saved);
    });
}

#[test]
fn the_browser_only_toolbar_is_in_japanese() {
    japanese(|| {
        let ctx = egui::Context::default();
        let draw = |master| {
            move |ui: &mut egui::Ui| {
                crate::selection_ui::toolbar(ui, true, master);
            }
        };
        run(&ctx, vec![], draw(false));
        let output = run(&ctx, vec![], draw(false));
        for label in ["音色一覧", "エフェクト一覧", "お気に入り / ルーティング"]
        {
            assert!(has(&output, label), "{label}");
        }
        no_english(&output, PREFIXES);
        let output = run(&ctx, vec![], draw(true));
        assert!(!has(&output, "音色一覧"), "master effects choose no patch");
        assert!(has(&output, "Master effect・閉じると保存して戻る"));
        no_english(&output, PREFIXES);
    });
}

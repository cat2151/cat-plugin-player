//! Add a Japanese fallback when a window is about to display Japanese text.
use eframe::egui;
use std::path::PathBuf;

fn key() -> egui::Id {
    egui::Id::new("japanese_font_requested")
}

fn needed(text: &str) -> bool {
    text.chars().any(|c| {
        matches!(c,
        '\u{3000}'..='\u{30ff}' | '\u{31f0}'..='\u{31ff}' | '\u{3400}'..='\u{9fff}'
        | '\u{f900}'..='\u{faff}' | '\u{ff01}'..='\u{ff9f}' | '\u{20000}'..='\u{2fa1f}')
    })
}

pub(crate) fn add_for_text(ctx: &egui::Context, text: &str) {
    if !text.is_ascii()
        && !ctx.data(|data| data.get_temp::<bool>(key()).unwrap_or(false))
        && needed(text)
    {
        add(ctx);
    }
}

/// Takes effect from the next frame.
pub(crate) fn add(ctx: &egui::Context) {
    if ctx.data_mut(|data| {
        let requested = data.get_temp::<bool>(key()).unwrap_or(false);
        data.insert_temp(key(), true);
        requested
    }) {
        return;
    }
    let windows = std::env::var_os("WINDIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("C:/Windows"));
    let Some(bytes) = ["meiryo.ttc", "msgothic.ttc"]
        .iter()
        .find_map(|font| std::fs::read(windows.join("Fonts").join(font)).ok())
    else {
        return;
    };
    ctx.add_font(egui::epaint::text::FontInsert::new(
        "japanese",
        egui::FontData::from_owned(bytes),
        [egui::FontFamily::Proportional, egui::FontFamily::Monospace]
            .into_iter()
            .map(|family| egui::epaint::text::InsertFontFamily {
                family,
                priority: egui::epaint::text::FontPriority::Lowest,
            })
            .collect(),
    ));
    ctx.request_repaint();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn browser_font_is_requested_only_when_japanese_text_is_drawn() {
        let ctx = egui::Context::default();
        let requested = || ctx.data(|data| data.get_temp::<bool>(key()).unwrap_or(false));
        let text = "Browse patch failed: Surge XT — piano";
        let font = egui::FontId::proportional(14.0);
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            add_for_text(ctx, text);
            assert!(!ctx.fonts(|fonts| fonts.has_glyph(&font, '配')));
        });
        assert!(!requested());
        let windows = std::env::var_os("WINDIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("C:/Windows"));
        let available = ["meiryo.ttc", "msgothic.ttc"]
            .iter()
            .any(|font| windows.join("Fonts").join(font).is_file());
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            add_for_text(ctx, "Browse patch failed: サイドチェインの配線");
        });
        assert!(requested());
        if available {
            let _ = ctx.run(egui::RawInput::default(), |ctx| {
                assert!(ctx.fonts(|fonts| fonts.has_glyph(&font, '配')));
            });
        }
        assert!(!needed("Classical Trompette à anche"));
    }
}

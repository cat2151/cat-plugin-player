//! App-specific scan and playback adapter for the shared installer.
use crate::ffi;
use crate::status_line::StatusLine;
#[path = "../shared/first_instrument_install.rs"]
mod shared;
pub use shared::FirstInstrument;
pub(crate) use shared::japanese_font;

/// The dialog follows `--lang` too, not only the Windows language.
fn follow_app_language(installer: &mut FirstInstrument) {
    installer.set_japanese(crate::i18n::language() == crate::i18n::Language::Ja);
}

impl crate::App {
    pub(crate) fn first_instrument_dialog(&mut self, ctx: &eframe::egui::Context) {
        follow_app_language(&mut self.first_instrument);
        if let Some(result) = self
            .first_instrument
            .show(ctx, !self.scanning && self.pending.is_none())
        {
            match result {
                Ok(()) => {
                    self.effect_catalog.refresh_after_install();
                    self.start_scan(true);
                }
                Err(detail) => {
                    self.status = StatusLine::new("status_install_failed", &[("error", &detail)]);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::testing;
    use eframe::egui;

    fn offer_texts() -> Vec<String> {
        let ctx = egui::Context::default();
        let mut installer = FirstInstrument::default();
        follow_app_language(&mut installer);
        installer.on_scan(&[]);
        let mut output = None;
        // A modal is measured on its first frame and painted on the second.
        for _ in 0..2 {
            output = Some(crate::egui_frame::headless(ctx.run_pass(
                egui::RawInput::default(),
                |ctx| {
                    installer.show(ctx, false);
                },
            )));
        }
        testing::painted_texts(&output.unwrap())
    }

    #[test]
    fn the_dialog_follows_the_app_language_not_windows() {
        let english = offer_texts();
        assert!(
            english.iter().any(|t| t == "No instrument found"),
            "{english:?}"
        );
        assert!(english.iter().all(|t| t.is_ascii()), "{english:?}");
        let japanese = testing::japanese(offer_texts);
        assert!(
            japanese
                .iter()
                .any(|t| t == "オーディオプラグインがありません"),
            "{japanese:?}"
        );
        assert!(!japanese.iter().any(|t| t == "No instrument found"));
    }
}

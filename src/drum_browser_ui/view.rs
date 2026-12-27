//! The drum browser drawn from values; what the user asked for goes back to the app.
use super::{feedback::Feedback, rows::KitState, *};
use crate::{
    drum_browser::Browser,
    i18n::{render, t},
    patch_catalog::Candidate,
};

pub(crate) struct View<'a> {
    /// Choosing a kit for the editor: Select and Cancel buttons.
    pub choose: bool,
    /// `None` while the editor plays the kit live.
    pub feedback: Option<Feedback>,
    pub playing: Option<u8>,
    pub notice: Option<&'a str>,
    pub status: &'a str,
    pub state: &'a dyn Fn(&Candidate) -> KitState,
}

#[derive(Default)]
pub(crate) struct Asked {
    pub choose: bool,
    pub cancel: bool,
    pub velocity: bool,
    pub filter: bool,
    pub kit: Option<usize>,
    pub note: Option<u8>,
}

pub(crate) fn show(ui: &mut egui::Ui, browser: &mut Browser, view: &View) -> Asked {
    let mut asked = Asked::default();
    egui::Panel::top("drum_search").show(ui, |ui| {
        if view.choose {
            ui.horizontal(|ui| {
                asked.choose = ui.button(t("drum_select")).clicked();
                asked.cancel = ui.button(t("drum_cancel")).clicked();
            });
        }
        if let Some(feedback) = &view.feedback {
            super::feedback::show(ui, feedback);
            let mut compare = browser.compare_velocity;
            asked.velocity = ui
                .checkbox(&mut compare, t("drum_velocity_short"))
                .on_hover_ui(|ui| {
                    crate::command_palette::shortcut_hint(ui, t("drum_velocity"), "V");
                })
                .changed();
        }
        ui.separator();
        ui.horizontal(|ui| {
            let count = browser.results.len().to_string();
            ui.label(render("drum_kit_count", &[("count", &count)]));
            if browser.editing.is_some() {
                let response = ui.add(
                    egui::TextEdit::singleline(&mut browser.saved.query)
                        .id_salt("drum_query")
                        .desired_width(ui.available_width()),
                );
                response.request_focus();
                asked.filter = response.changed();
            } else {
                ui.label(format!("/ {}", browser.saved.query));
            }
        });
    });
    egui::Panel::bottom("drum_status").show(ui, |ui| {
        if let Some(error) = &browser.error {
            ui.colored_label(egui::Color32::YELLOW, error);
        }
        if let Some(notice) = view.notice {
            ui.label(notice);
        }
        ui.add(egui::Label::new(view.status).truncate())
            .on_hover_text(view.status);
    });
    egui::CentralPanel::default().show(ui, |ui| {
        super::layout::fit_window(browser, ui);
        let area = ui.available_rect_before_wrap();
        let gap = ui.spacing().item_spacing.x;
        let width = super::layout::left_width(browser, ui, (area.width() - gap).max(1.0));
        let left = egui::Rect::from_min_size(area.min, egui::vec2(width, area.height()));
        let right = egui::Rect::from_min_max(egui::pos2(left.max.x + gap, area.min.y), area.max);
        let kits = browser.saved.focus == Focus::Kits;
        let title = |key, focused| {
            if focused {
                format!("▶ {}", t(key))
            } else {
                t(key).to_owned()
            }
        };
        focus::pane(ui, left, &title("drum_kits", kits), kits, |ui| {
            asked.kit = super::rows::kits(ui, browser, view.state);
        });
        focus::pane(ui, right, &title("drum_notes", !kits), !kits, |ui| {
            asked.note = super::rows::notes_of_kit(ui, browser, view.playing);
        });
        #[cfg(test)]
        ui.ctx()
            .data_mut(|d| d.insert_temp(egui::Id::unique("drum_panes"), [left, right]));
    });
    asked
}

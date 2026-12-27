//! One routing row and the pane's header, drawn from values the app read beforehand.
use crate::i18n::{render, t};
use crate::plugin_list::PluginKind;
use eframe::egui;

pub(crate) struct Row<'a> {
    pub(crate) id: i32,
    pub(crate) kind: PluginKind,
    pub(crate) label: &'a str,
    pub(crate) bypassed: bool,
    /// `(is a favorite, name)` of the saved sound this instance came from.
    pub(crate) last: Option<(bool, &'a str)>,
    pub(crate) ui_visible: bool,
    /// Actions wait for loading or scanning.
    pub(crate) busy: bool,
    /// Reordering and favoriting also wait for a restore.
    pub(crate) restoring: bool,
    pub(crate) can_favorite: bool,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Asked {
    pub(crate) add_favorite: bool,
    pub(crate) toggle_ui: bool,
    pub(crate) remove: bool,
}

/// The chain and, while effects are loaded, `Some(bypassed)`; returns a new bypass choice.
pub(crate) fn header(ui: &mut egui::Ui, chain: &str, bypass: Option<bool>) -> Option<bool> {
    ui.label(chain);
    let mut bypass = bypass?;
    (ui.checkbox(&mut bypass, t("routing_bypass")))
        .on_hover_text(t("routing_bypass_tip"))
        .changed()
        .then_some(bypass)
}

/// `icon` draws the plugin's icon between the drag handle and the name.
pub(crate) fn show(ui: &mut egui::Ui, row: &Row, icon: impl FnOnce(&mut egui::Ui)) -> Asked {
    let mut asked = Asked::default();
    let effect = row.kind == PluginKind::Effect;
    ui.horizontal(|ui| {
        if effect {
            let handle = ui
                .add_enabled(
                    !row.busy && !row.restoring,
                    egui::Button::new("::")
                        .sense(egui::Sense::drag())
                        .min_size(egui::vec2(28.0, ui.spacing().interact_size.y)),
                )
                .on_hover_cursor(egui::CursorIcon::Grab)
                .on_hover_text(t("routing_drag_tip"));
            handle.dnd_set_drag_payload(row.id);
        }
        icon(ui);
        let color = if row.bypassed {
            ui.visuals().weak_text_color()
        } else {
            row.kind.color(ui.visuals().dark_mode)
        };
        let mut heading = egui::text::LayoutJob::default();
        let format = |color| egui::TextFormat {
            color,
            ..Default::default()
        };
        heading.append(&format!("{}: ", row.kind.text()), 0.0, format(color));
        let name = if row.bypassed {
            render("routing_bypassed", &[("name", row.label)])
        } else {
            row.label.to_owned()
        };
        let name_color = if row.bypassed {
            color
        } else {
            ui.visuals().text_color()
        };
        heading.append(&name, 0.0, format(name_color));
        ui.add(egui::Label::new(heading).wrap());
    });
    if let Some((favorite, name)) = row.last {
        let key = if favorite {
            "routing_last_favorite"
        } else {
            "routing_last_history"
        };
        ui.label(render(key, &[("name", name)]));
    }
    ui.horizontal_wrapped(|ui| {
        let can_favorite = !row.busy && !row.restoring && row.can_favorite;
        asked.add_favorite =
            (ui.add_enabled(can_favorite, egui::Button::new(t("routing_add_favorite")))).clicked();
        let toggle = ui.button(t(if row.ui_visible {
            "routing_hide_ui"
        } else {
            "routing_show_ui"
        }));
        let hover = if row.kind == PluginKind::Instrument {
            "routing_instrument_ui_tip"
        } else {
            "routing_effect_ui_tip"
        };
        asked.toggle_ui = toggle.on_hover_text(t(hover)).clicked();
        asked.remove =
            (ui.add_enabled(!row.busy, egui::Button::new(t("routing_remove")))).clicked();
    });
    asked
}

/// The name that follows the pointer while an effect is dragged.
pub(crate) fn drag_preview(ctx: &egui::Context, pos: egui::Pos2, name: &str) {
    egui::Area::new(egui::Id::unique("routing_drag_preview"))
        .order(egui::Order::Tooltip)
        .interactable(false)
        .fixed_pos(pos + egui::vec2(16.0, 16.0))
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                let text = render("routing_dragging", &[("name", name)]);
                ui.add(egui::Label::new(text).selectable(false));
            });
        });
}

#[cfg(test)]
mod tests;

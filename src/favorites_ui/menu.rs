//! The Library pane's tabs, ☰ items and dialogs, drawn from plain state so they need no host.
use crate::{
    dock::{LayoutList, Pane},
    favorites::Favorites,
    i18n::t,
    main_menu::Menu,
};
use eframe::egui;

#[cfg(test)]
mod tests;

pub(crate) fn tabs(ui: &mut egui::Ui, favorites: &mut Favorites) {
    let tabs = [
        (true, false, "library_tab_favorites"),
        (true, true, "library_tab_history"),
        (false, false, "library_tab_plugins"),
    ];
    for (show, history, key) in tabs {
        let on = (favorites.show, favorites.show && favorites.show_history) == (show, history);
        if ui.selectable_label(on, t(key)).clicked() {
            favorites.show = show;
            favorites.show_history = history;
        }
    }
}

/// What the ☰ menu may do this frame.
pub(crate) struct Settings<'a> {
    pub favorites_tab: bool,
    pub can_sort: bool,
    pub can_rescan: bool,
    pub can_rebuild: bool,
    pub prefer_clap: bool,
    pub reorder_mode: &'a mut bool,
    pub closed: &'a [Pane],
    pub can_pick_layout: bool,
}

/// What the ☰ menu asked for, by its key or its item.
#[derive(Default)]
pub(crate) struct Asked {
    pub sort: bool,
    pub prefer_clap: Option<bool>,
    pub rescan: bool,
    pub rebuild: bool,
    pub pane: Option<Pane>,
    pub layout_list: Option<LayoutList>,
}

pub(crate) fn settings(ui: &mut egui::Ui, s: Settings<'_>) -> Asked {
    let mut asked = Asked::default();
    Menu::Settings.button(ui, |ui| {
        let ctx = ui.ctx().clone();
        let take = |key| Menu::Settings.take(&ctx, key);
        if s.favorites_tab && take(egui::Key::O) {
            *s.reorder_mode = !*s.reorder_mode;
        }
        let mut prefer_clap = s.prefer_clap;
        if take(egui::Key::D) {
            prefer_clap = !prefer_clap;
            asked.prefer_clap = Some(prefer_clap);
        }
        asked.sort |= s.can_sort && take(egui::Key::N);
        asked.rescan |= s.can_rescan && take(egui::Key::Y);
        asked.rebuild |= s.can_rebuild && take(egui::Key::R);
        ui.label(t("library_settings"));
        ui.add_enabled_ui(s.favorites_tab, |ui| {
            ui.checkbox(s.reorder_mode, t("library_reorder"));
        });
        if (ui.add_enabled(s.can_sort, egui::Button::new(t("library_sort"))))
            .on_hover_text(t("library_sort_tip"))
            .clicked()
        {
            asked.sort = true;
            egui::Popup::close_all(&ctx);
        }
        ui.separator();
        if (ui.checkbox(&mut prefer_clap, t("library_clap_only")))
            .on_hover_text(t("library_clap_only_tip"))
            .changed()
        {
            asked.prefer_clap = Some(prefer_clap);
        }
        ui.separator();
        if (ui.add_enabled(s.can_rescan, egui::Button::new(t("library_rescan")))).clicked() {
            asked.rescan = true;
            egui::Popup::close_all(&ctx);
        }
        if (ui.add_enabled(s.can_rebuild, egui::Button::new(t("library_rebuild")))).clicked() {
            asked.rebuild = true;
            egui::Popup::close_all(&ctx);
        }
        asked.pane = crate::dock::reopen_items(ui, s.closed);
        asked.layout_list = crate::dock::layout_items(ui, s.can_pick_layout);
    });
    asked
}

/// `Some(true)` to rescan, `Some(false)` to close without scanning.
pub(crate) fn rescan_dialog(ctx: &egui::Context, can_rescan: bool) -> Option<bool> {
    let mut confirm = false;
    let mut cancel = false;
    let response = egui::Modal::new(egui::Id::unique("rescan_confirmation")).show(ctx, |ui| {
        ui.set_max_width(360.0);
        ui.heading(t("library_rescan_title"));
        ui.label(t("library_rescan_body"));
        ui.label(t("library_rescan_busy"));
        ui.horizontal(|ui| {
            cancel = ui.button(t("library_cancel")).clicked();
            confirm = (ui.add_enabled(can_rescan, egui::Button::new(t("library_rescan_confirm"))))
                .clicked();
        });
    });
    if cancel || response.should_close() {
        Some(false)
    } else {
        confirm.then_some(true)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Rename {
    Editing,
    Save,
    Close,
}

pub(crate) fn rename_dialog(ctx: &egui::Context, name: &mut String) -> Rename {
    let mut open = true;
    let mut save = false;
    let mut cancel = false;
    egui::Window::new(t("library_rename_title"))
        .collapsible(false)
        .resizable(false)
        .open(&mut open)
        .show(ctx, |ui| {
            let response = ui.text_edit_singleline(name);
            save = response.lost_focus()
                && ui.input(|i| i.key_pressed(egui::Key::Enter))
                && !name.trim().is_empty();
            ui.horizontal(|ui| {
                let named = !name.trim().is_empty();
                save |= (ui.add_enabled(named, egui::Button::new(t("library_save")))).clicked();
                cancel = ui.button(t("library_cancel")).clicked();
            });
        });
    if !open || cancel {
        Rename::Close
    } else if save {
        Rename::Save
    } else {
        Rename::Editing
    }
}

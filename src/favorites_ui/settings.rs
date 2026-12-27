//! What the Library ☰ menu and its dialogs change in the app.
use super::menu;
use crate::status_line::StatusLine;
use crate::{App, i18n::render};
use eframe::egui;

impl App {
    pub(crate) fn save_library_tab(&mut self) {
        // A tab switch during startup must preserve slots still restoring.
        self.config_error = self
            .config_path
            .as_ref()
            .map_err(Clone::clone)
            .and_then(|path| {
                let mut status = crate::status::Status::load(path)?;
                status.show_favorites = Some(self.favorites.show);
                status.show_history = self.favorites.show_history;
                status.save(path)
            })
            .err()
            .map(|error| render("library_tab_error", &[("error", &error)]));
    }

    pub(crate) fn can_sort_favorites(&self) -> bool {
        self.favorites.show
            && !self.favorites.show_history
            && self.filter.is_empty()
            && self.favorites.error.is_none()
            && !self.actions_busy()
            && !self.scanning
            && !self.restoring
    }

    pub(crate) fn can_rescan(&self) -> bool {
        !self.scanning && !self.actions_busy() && !self.restoring
    }

    pub(crate) fn set_prefer_clap(&mut self, prefer_clap: bool) {
        let result = self
            .config_path
            .as_ref()
            .map_err(Clone::clone)
            .and_then(|path| crate::config::save_prefer_clap(path, prefer_clap));
        match result {
            Ok(()) => self.prefer_clap = prefer_clap,
            Err(error) => self.status = StatusLine::new("library_clap_error", &[("error", &error)]),
        }
    }

    pub(super) fn rescan_confirmation(&mut self, ctx: &egui::Context) {
        if !self.confirm_rescan {
            return;
        }
        match menu::rescan_dialog(ctx, self.can_rescan()) {
            Some(true) => {
                self.confirm_rescan = false;
                self.start_scan(true);
            }
            Some(false) => self.confirm_rescan = false,
            None => {}
        }
    }

    pub(super) fn favorite_name_dialog(&mut self, ctx: &egui::Context) {
        let Some((id, mut name)) = self.favorites.rename.clone() else {
            return;
        };
        let outcome = menu::rename_dialog(ctx, &mut name);
        self.favorites.rename = Some((id.clone(), name.clone()));
        let saved = outcome == menu::Rename::Save && self.rename_favorite(&id, &name);
        if outcome == menu::Rename::Close || saved {
            self.favorites.rename = None;
        }
    }
}

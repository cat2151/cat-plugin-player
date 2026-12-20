//! The app's contents of each pane.
use super::{Contents, Dock, Pane};
use crate::App;
use eframe::egui;

/// Narrower than this, analysis stacks its views instead of putting them side by side.
const ANALYSIS_COLUMNS_WIDTH: f32 = 600.0;

impl App {
    /// Whether D and A open the menus: off while another window or a dialog takes the keys.
    pub(crate) fn menu_keys_enabled(&self, ctx: &egui::Context) -> bool {
        !crate::routing_ui::effect_ui::is_open(ctx)
            && !self.mml_input.open
            && !self.browser_open()
            && self.favorites.rename.is_none()
            && !self.confirm_rescan
            && !self.first_instrument.dialog_open()
    }
}

impl Contents for App {
    fn dock(&mut self) -> &mut Dock {
        &mut self.dock
    }

    fn menu_keys(&mut self, ctx: &egui::Context) {
        crate::main_menu::keyboard(ctx, self.menu_keys_enabled(ctx));
    }

    fn dock_keys(&mut self, ctx: &egui::Context) -> bool {
        self.menu_keys_enabled(ctx)
    }

    fn pane(&mut self, ui: &mut egui::Ui, pane: Pane) {
        match pane {
            Pane::Playback => {
                egui::ScrollArea::vertical()
                    .id_salt("playback_scroll")
                    .auto_shrink(false)
                    .show(ui, |ui| self.playback_controls(ui));
            }
            Pane::Library => self.library_panel(ui),
            Pane::Routing => self.routing_panel(ui),
            Pane::Analysis => {
                let ctx = ui.ctx().clone();
                let stacked = ui.available_width() < ANALYSIS_COLUMNS_WIDTH;
                egui::ScrollArea::vertical()
                    .id_salt("analysis_scroll")
                    .auto_shrink(false)
                    .show(ui, |ui| self.analysis_contents(ui, &ctx, stacked));
            }
        }
    }
}

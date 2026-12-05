//! Responsive placement of sequence and browser controls.
use crate::App;
use eframe::egui;

const SEQUENCE_MIN_WIDTH: f32 = 520.0;
const BROWSE_WIDTH: f32 = 150.0;

#[cfg(test)]
mod tests;

pub(crate) fn take_favorite_shortcut(ctx: &egui::Context, enabled: bool) -> bool {
    enabled
        && !crate::patch_browser_ui::editing_text(ctx)
        && ctx.input_mut(|input| {
            let pressed = input.events.iter().any(|event| {
                matches!(event, egui::Event::Key {
                    key: egui::Key::F, pressed: true, repeat: false, modifiers, ..
                } if *modifiers == egui::Modifiers::NONE)
            });
            pressed && input.consume_key(egui::Modifiers::NONE, egui::Key::F)
        })
}

impl App {
    /// A browser window takes the keys the main window would otherwise handle.
    pub(crate) fn browser_open(&self) -> bool {
        self.patch_browser.open || self.effect_browser.open || self.drum_browser.open
    }

    /// Single-letter shortcuts of the main window; off while a child window or text field takes keys.
    pub(crate) fn main_shortcut(&self, ctx: &egui::Context, key: egui::Key) -> bool {
        let editing_text = ctx
            .memory(|memory| memory.focused())
            .is_some_and(|id| egui::text_edit::TextEditState::load(ctx, id).is_some());
        !self.mml_input.open
            && !self.browser_open()
            && !editing_text
            && ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, key))
    }

    pub(crate) fn library_shortcuts(&mut self, ctx: &egui::Context, editing_before: bool) {
        let enabled = !editing_before
            && !self.mml_input.open
            && !self.browser_open()
            && self.favorites.rename.is_none()
            && !self.confirm_rescan
            && !self.first_instrument.dialog_open();
        if take_favorite_shortcut(ctx, enabled) {
            if let Some(id) = self.instrument_id() {
                self.add_favorite(id);
            }
        }
        if enabled && self.main_shortcut(ctx, egui::Key::Slash) {
            ctx.memory_mut(|memory| memory.request_focus(egui::Id::unique("library_filter")));
        }
        let key = |app: &Self, key| enabled && app.main_shortcut(ctx, key);
        if key(self, egui::Key::L) {
            // Favorites -> History -> Plugins -> Favorites.
            let favorites = &mut self.favorites;
            (favorites.show, favorites.show_history) =
                match (favorites.show, favorites.show_history) {
                    (true, false) => (true, true),
                    (true, true) => (false, false),
                    _ => (true, false),
                };
            self.save_library_tab();
        }
    }

    pub(crate) fn playback_controls(&mut self, ui: &mut egui::Ui) {
        if self.can_open_drums() && self.main_shortcut(ui.ctx(), egui::Key::G) {
            self.open_drum_browser();
            ui.ctx().request_repaint();
        }
        if self.main_shortcut(ui.ctx(), egui::Key::T) {
            self.open_patch_browser();
            ui.ctx().request_repaint();
        }
        if self.main_shortcut(ui.ctx(), egui::Key::E) || self.main_shortcut(ui.ctx(), egui::Key::X)
        {
            self.open_effect_browser();
            ui.ctx().request_repaint();
        }
        if self.selection.is_none() && self.main_shortcut(ui.ctx(), egui::Key::R) {
            self.request_main_random(ui.ctx());
            ui.ctx().request_repaint();
        }
        let spacing = ui.spacing().item_spacing.x;
        let sequence_width = ui.available_width() - BROWSE_WIDTH - spacing;
        if sequence_width >= SEQUENCE_MIN_WIDTH {
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(
                    egui::vec2(sequence_width, 0.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| self.sequence_controls(ui),
                );
                ui.allocate_ui_with_layout(
                    egui::vec2(BROWSE_WIDTH, 0.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| self.browse_controls(ui),
                );
            });
        } else {
            self.sequence_controls(ui);
            self.browse_controls(ui);
        }
    }

    fn browse_controls(&mut self, ui: &mut egui::Ui) {
        ui.group(|ui| {
            if !self.drum_kit_active()
                && ui
                    .add_enabled(
                        self.can_open_drums() && !self.drum_browser.open,
                        egui::Button::new("Drum kits (G)"),
                    )
                    .clicked()
            {
                self.open_drum_browser();
            }
            if ui
                .add_enabled(
                    !self.mml_input.open && !self.patch_browser.open,
                    egui::Button::new("Browse patches"),
                )
                .on_hover_text(
                    "Open patch browser (T)
R: random patch from its filtered results",
                )
                .clicked()
            {
                self.open_patch_browser();
            }
            if ui
                .add_enabled(
                    !self.mml_input.open && !self.effect_browser.open,
                    egui::Button::new("Browse effects"),
                )
                .on_hover_text("Open effect browser (E / X)")
                .clicked()
            {
                self.open_effect_browser();
            }
        });
    }
}

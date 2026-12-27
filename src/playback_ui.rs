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
        if take_favorite_shortcut(ctx, enabled)
            && let Some(id) = self.instrument_id()
        {
            self.add_favorite(id);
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
        let drums =
            (!self.drum_kit_active()).then_some(self.can_open_drums() && !self.drum_browser.open);
        let patches = !self.mml_input.open && !self.patch_browser.open;
        let effects = !self.mml_input.open && !self.effect_browser.open;
        match browse_buttons(ui, drums, patches, effects) {
            Some(Browse::Drums) => self.open_drum_browser(),
            Some(Browse::Patches) => self.open_patch_browser(),
            Some(Browse::Effects) => self.open_effect_browser(),
            None => (),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Browse {
    Drums,
    Patches,
    Effects,
}

/// Each `bool` enables its button; `drums` is `None` while a drum kit plays, whose row opens kits.
pub(crate) fn browse_buttons(
    ui: &mut egui::Ui,
    drums: Option<bool>,
    patches: bool,
    effects: bool,
) -> Option<Browse> {
    use crate::i18n::t;
    let mut asked = None;
    ui.group(|ui| {
        if let Some(enabled) = drums
            && (ui.add_enabled(enabled, egui::Button::new(t("playback_drum_kits")))).clicked()
        {
            asked = Some(Browse::Drums);
        }
        if (ui.add_enabled(patches, egui::Button::new(t("playback_patches"))))
            .on_hover_text(t("playback_patches_tip"))
            .clicked()
        {
            asked = Some(Browse::Patches);
        }
        if (ui.add_enabled(effects, egui::Button::new(t("playback_effects"))))
            .on_hover_text(t("playback_effects_tip"))
            .clicked()
        {
            asked = Some(Browse::Effects);
        }
    });
    asked
}

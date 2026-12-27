//! Two bounded scrolling panes in the player's usual independent browser viewport.
use crate::{
    App,
    drum_browser::{Audition, Focus, identity, notes, same},
};
use eframe::egui::{self, Key, Modifiers};

mod feedback;
mod focus;
mod keyboard;
mod layout;
mod rows;
#[cfg(test)]
mod tests;
mod view;

use view::{View, show};

pub(crate) fn viewport() -> egui::ViewportId {
    egui::ViewportId::from_hash_of("drum_kit_browser")
}

impl App {
    pub(crate) fn drum_browser_ui(&mut self, ctx: &egui::Context) {
        if !self.drum_browser.open {
            return;
        }
        self.sync_drum_catalog();
        self.start_opening_drum_audition();
        let focus = std::mem::take(&mut self.drum_browser.focus_window)
            || crate::command_palette::take_focus(ctx, crate::command_palette::Screen::Drum);
        let commands = crate::command_palette::commands(self, crate::command_palette::Screen::Drum);
        let allowed = crate::command_palette::allowed(self, crate::command_palette::Screen::Drum);
        ctx.show_viewport_immediate(
            viewport(),
            egui::ViewportBuilder::default()
                // cat-smf-editor finds the resident player's window by this title.
                .with_title("Drum kits")
                .with_inner_size([layout::INITIAL_WIDTH, 750.0])
                .with_min_inner_size([360.0, 300.0]),
            |ui, _| {
                let ctx = &ui.ctx().clone();
                if focus {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                crate::japanese_font::add(ctx);
                let input = crate::command_palette::begin(
                    ctx,
                    commands.clone(),
                    allowed && !crate::help_overlay::is_open(ctx),
                );
                // A search owns all text, including '?' and shortcut letters.
                if self.drum_browser.editing.is_none() {
                    crate::help_overlay::show(
                        ctx,
                        if self.live_resident_kit() {
                            crate::help_overlay::Page::DrumLive
                        } else if self.resident_kit() {
                            crate::help_overlay::Page::DrumSelect
                        } else {
                            crate::help_overlay::Page::Drum
                        },
                    );
                }
                self.draw_drum_browser(ui);
                crate::command_palette::end(ctx, input);
                ctx.request_repaint_after(std::time::Duration::from_millis(50));
                ctx.request_repaint_after_for(
                    std::time::Duration::from_millis(50),
                    egui::ViewportId::ROOT,
                );
            },
        );
    }

    pub(crate) fn draw_drum_browser(&mut self, ui: &mut egui::Ui) {
        let ctx = &ui.ctx().clone();
        if ctx.input(|i| i.viewport().close_requested()) {
            self.close_drum_browser();
            return;
        }
        self.drum_keyboard(ctx);
        if !self.drum_browser.open {
            return;
        }
        let live = self.live_resident_kit();
        let feedback = (!live).then(|| self.drum_feedback());
        let playing = self.current_drum_note();
        let (plugins, requests) = (&self.plugins, &self.patch_browser.requests);
        let view = View {
            choose: self.resident_kit() && !live,
            feedback,
            playing,
            notice: self.patch_catalog.drum_notice(),
            status: &self.status,
            state: &|candidate| rows::kit_state(plugins, requests, candidate),
        };
        let asked = show(ui, &mut self.drum_browser, &view);
        if asked.velocity {
            self.toggle_drum_velocity();
        }
        if asked.filter {
            self.filter_drums();
        }
        if let Some(index) = asked.kit {
            self.drum_browser.saved.focus = Focus::Kits;
            self.select_drum_kit(index);
            self.save_drum_cursor();
        }
        if let Some(note) = asked.note
            && let Some(candidate) = self.drum_browser.selected().cloned()
        {
            self.drum_browser.saved.focus = Focus::Notes;
            self.drum_browser.saved.set_note(&candidate, note);
            self.request_drum_audition(Audition::Note(note), false);
            self.save_drum_cursor();
        }
        self.drum_browser.scroll = false;
        if asked.choose {
            self.confirm_resident_kit();
        }
        if asked.cancel {
            self.close_drum_browser();
        }
    }

    fn filter_drums(&mut self) {
        let previous = self.drum_browser.selected;
        self.drum_browser.filter();
        if previous != self.drum_browser.selected {
            self.stop_drum_preview();
            self.request_selected_drum_kit();
        }
        self.save_drum_cursor();
    }
}

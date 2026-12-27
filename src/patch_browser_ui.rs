//! Independent browser viewport. Native work is requested by identity, never by a painted row.
use crate::status_line::StatusLine;
use crate::{
    App,
    i18n::{render, t},
    patch_browser::Browser,
};
use cmrt_patch_select::{
    FilterGroup,
    plugin_menu::{PluginMenu, PluginMode, plugin_mode, toggle_plugin_term},
};
use eframe::egui::{self, Color32, Key};

pub(crate) use row_colors::RowTint;

const PINK: Color32 = Color32::from_rgb(255, 135, 190);

impl App {
    pub(crate) fn browser_ui(&mut self, ctx: &egui::Context) {
        if self.selecting_master() {
            self.patch_browser.open = false;
            return;
        }
        if self.patch_browser.main_random_waiting_for_paint(ctx) {
            return;
        }
        self.update_browser_snapshot(ctx);
        self.poll_main_random();
        let browser = &mut self.patch_browser;
        if browser.open && browser.reveal_pending && browser.snapshot.is_some() {
            browser.reveal_pending = false;
            browser.reveal_playing();
            // Prefer patches that can play immediately under the existing load gate.
            if browser.random_on_open.take() == Some(browser.role)
                && !browser
                    .select_random_matching(|patch| !patch.measurement.is_heavy_offline_load())
            {
                browser.select_random();
            }
        }
        if self.patch_browser.open {
            let focus = self.take_browser_focus(crate::cli::Browser::Patch)
                || crate::command_palette::take_focus(ctx, crate::command_palette::Screen::Patch);
            let palette_commands =
                crate::command_palette::commands(self, crate::command_palette::Screen::Patch);
            let palette_allowed =
                crate::command_palette::allowed(self, crate::command_palette::Screen::Patch);
            // The title stays English: cat-smf-editor finds this window by it.
            let mut builder = egui::ViewportBuilder::default()
                .with_title("Browse patches")
                .with_inner_size([1100.0, 750.0])
                .with_min_inner_size([360.0, 420.0])
                .with_maximized(true);
            if focus {
                builder = builder.with_active(true);
            }
            if self.patch_browser.window_position.is_none() {
                self.patch_browser.window_position =
                    ctx.input(|input| input.viewport().outer_rect.map(|rect| rect.min));
            }
            if let Some(position) = self.patch_browser.window_position {
                builder = builder.with_position(position);
            }
            let selecting = self.selection.is_some();
            // Esc in the heavy-load confirmation belongs to the dialog, not the browser.
            let exits = (selecting || self.resident.is_some())
                && self.patch_browser.requests.confirmation.is_none();
            let selection_error = selecting.then(|| self.config_error.clone()).flatten();
            let browser_only = self
                .selection
                .as_ref()
                .is_some_and(|s| s.browser_only.is_some());
            let mut action = None;
            let mut exit_selection = false;
            ctx.show_viewport_immediate(browser_viewport(), builder, |ui, _class| {
                let ctx = &ui.ctx().clone();
                self.catalog_startup.observe_activity(ctx);
                let palette_input = crate::command_palette::begin(
                    ctx,
                    palette_commands.clone(),
                    palette_allowed && !crate::help_overlay::is_open(ctx),
                );
                crate::help_overlay::show(ctx, crate::help_overlay::Page::Patch);
                if focus {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                crate::selection::show_error(ui, selection_error.as_deref());
                action = crate::selection_ui::toolbar(ui, browser_only, false);
                if exits && crate::selection::exit_key(ctx) {
                    ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                    exit_selection = true;
                    return;
                }
                self.patch_browser
                    .show(ui, self.patch_catalog.notice(), &self.status);
                crate::command_palette::end(ctx, palette_input);
                // The live Host dispatcher remains in the root main-thread update.
                // Child focus and worker progress must keep that update awake.
                ctx.request_repaint_after_for(
                    std::time::Duration::from_millis(50),
                    egui::ViewportId::ROOT,
                );
                ctx.request_repaint_after(std::time::Duration::from_millis(50));
            });
            if exit_selection {
                self.browser_exit_requested();
            }
            self.selection_browser_closed(crate::cli::Browser::Patch);
            self.selection_action(action, ctx);
            if std::mem::take(&mut self.patch_browser.favorite_requested)
                && let Some(id) = self.instrument_id()
            {
                self.add_favorite(id);
            }
        }
    }
}

impl Browser {
    fn show(&mut self, ui: &mut egui::Ui, notice: Option<&str>, status: &StatusLine) {
        let ctx = &ui.ctx().clone();
        if !self.open {
            return;
        }
        crate::japanese_font::add_for_text(ctx, &self.query);
        if ctx.input(|input| input.viewport().close_requested()) {
            self.close();
            return;
        }
        let editing_before = editing_text(ctx);
        let browser = self;
        let confirming = browser.requests.confirmation.is_some();
        let heavy_progress = browser
            .requests
            .preparing
            .as_ref()
            .or(browser.requests.applying.as_ref())
            .is_some_and(|ticket| ticket.candidate.measurement.is_heavy_offline_load());
        let child =
            confirming || heavy_progress || browser.solo_draft.is_some() || browser.condition_menu;
        browser.body(ui, notice, status, !child);
        if browser.solo_draft.is_some() {
            browser.solo_overlay(ctx);
            return;
        }
        if browser.condition_menu {
            browser.conditions_menu(ctx);
            return;
        }
        if confirming {
            let ticket = browser.requests.confirmation.as_ref().unwrap().clone();
            crate::japanese_font::add_for_text(ctx, &ticket.candidate.display);
            let response =
                egui::Modal::new(egui::Id::unique("heavy_patch_confirmation")).show(ctx, |ui| {
                    ui.set_max_width((ctx.content_rect().width() - 48.0).max(200.0));
                    ui.heading(t("patch_confirm_heading"));
                    ui.label(format!(
                        "{} — {}",
                        ticket.candidate.plugin_name, ticket.candidate.display
                    ));
                    ui.colored_label(
                        PINK,
                        sample_size(ticket.candidate.measurement.sfz_sample_bytes),
                    );
                    ui.label(t("patch_heavy_warning"));
                    ui.label(t("patch_heavy_enter"));
                    ui.label(t("patch_heavy_esc"));
                    if ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, Key::Enter)) {
                        browser.requests.enter();
                    }
                });
            if response.should_close()
                || ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, Key::Escape))
            {
                browser.requests.confirmation = None;
            }
            return;
        } else if heavy_progress {
            egui::Modal::new(egui::Id::unique("heavy_patch_progress")).show(ctx, |ui| {
                ui.heading(t("patch_heavy_progress"));
                ui.spinner();
                ui.label(status.as_str());
                ui.label(t("patch_heavy_no_cancel"));
            });
            return;
        }
        if !browser.condition_menu
            && browser.solo_draft.is_none()
            && !editing_before
            && !editing_text(ctx)
        {
            browser.keys(ctx);
        }
        if !browser.condition_menu
            && browser.solo_draft.is_none()
            && ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, Key::Escape))
        {
            browser.close();
        }
    }
}

impl Browser {
    fn body(
        &mut self,
        ui: &mut egui::Ui,
        notice: Option<&str>,
        status: &StatusLine,
        enabled: bool,
    ) {
        self.status_panel(ui, status);
        egui::CentralPanel::default().show(ui, |ui| {
            if let Some(notice) = notice {
                ui.label(notice);
            } else if let Some(error) = &self.build_error {
                ui.colored_label(Color32::YELLOW, error);
            } else if self.snapshot.is_none() {
                ui.label(t("patch_preparing_catalog"));
            } else {
                ui.add_enabled_ui(enabled, |ui| self.controls(ui));
            }
        });
    }

    fn rebuild_conditions(&mut self) {
        self.snapshot = None;
        self.results.clear();
        self.selected = None;
        self.requests.invalidate();
        self.build_error = None;
    }

    fn keys(&mut self, ctx: &egui::Context) {
        if crate::playback_ui::take_favorite_shortcut(ctx, true) {
            self.count = None;
            self.favorite_requested = true;
            return;
        }
        if self.snapshot.is_none() {
            return;
        }
        let count = self.count;
        if let Some(count) = ctx.input_mut(|input| navigation::consume_count_digit(input, count)) {
            self.count = Some(count);
            return;
        }
        if ctx.input(|input| {
            input
                .events
                .iter()
                .any(|event| matches!(event, egui::Event::Key { pressed: true, .. }))
        }) {
            self.count = None;
        }
        if ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, Key::Enter)) {
            if self.confirm_on_enter {
                let applied = self.requests.selected.as_ref().is_some_and(|selected| {
                    self.requests.applied.as_ref().is_some_and(|applied| {
                        crate::patch_browser_requests::same(&selected.candidate, applied)
                    })
                });
                if !applied {
                    return;
                }
                self.confirmed = true;
            }
            self.close();
            return;
        }
        if ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, Key::M)) {
            self.solo_draft = Some(self.query.clone());
            ctx.request_repaint();
            return;
        }
        if ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, Key::Slash)) {
            // The typed "/" arrives in the same frame; the field gains focus only afterwards.
            ctx.memory_mut(|memory| memory.request_focus(egui::Id::unique("patch_browser_search")));
            return;
        }
        if self.error.is_some() {
            return;
        }
        if ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, Key::R)) {
            self.select_random();
        }
        if ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, Key::W)) {
            self.fit_columns = !self.fit_columns;
        }
        if let Some(forward) = ctx.input_mut(|input| {
            [(false, Key::OpenBracket), (true, Key::CloseBracket)]
                .into_iter()
                .find(|&(_, key)| input.consume_key(egui::Modifiers::NONE, key))
                .map(|(forward, _)| forward)
        }) {
            self.step_preset(forward);
        }
        if let Some((step, times)) = ctx.input_mut(navigation::consume_step)
            && !self.results.is_empty()
        {
            let at = self
                .selected
                .and_then(|index| self.results.iter().position(|&row| row == index));
            let times = times.saturating_mul(count.unwrap_or(1));
            let next = navigation::next_by(at, self.results.len(), self.list_columns, step, times);
            self.select(self.results[next]);
            self.scroll_to_selected = true;
        }
        if ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, Key::Space)) {
            self.requests.space();
        }
    }

    pub(crate) fn select_random(&mut self) {
        self.select_random_matching(|_| true);
    }

    fn select_random_matching(
        &mut self,
        eligible: impl Fn(&crate::patch_catalog::Candidate) -> bool,
    ) -> bool {
        if self.error.is_some() {
            return false;
        }
        let Some(snapshot) = &self.snapshot else {
            return false;
        };
        let Some(index) = crate::patch_preparation::choose(
            self.results
                .iter()
                .copied()
                .filter(|&index| eligible(&snapshot.candidates[index])),
            &mut rand::thread_rng(),
        ) else {
            return false;
        };
        self.select(index);
        true
    }
}

/// Sample size recorded in the patch catalog.
pub(crate) fn sample_size(bytes: Option<u64>) -> String {
    match bytes {
        None => t("patch_size_unmeasured").into(),
        Some(bytes) if bytes >= 1_000_000_000 => render(
            "patch_size_gb",
            &[("size", &format!("{:.1}", bytes as f64 / 1e9))],
        ),
        Some(bytes) => render(
            "patch_size_mb",
            &[("size", &format!("{:.1}", bytes as f64 / 1e6))],
        ),
    }
}

pub(crate) fn editing_text(ctx: &egui::Context) -> bool {
    ctx.memory(|memory| memory.focused())
        .is_some_and(|id| egui::text_edit::TextEditState::load(ctx, id).is_some())
}

fn compact_label(ui: &mut egui::Ui, text: String) {
    ui.add(egui::Label::new(&text).truncate())
        .on_hover_text(text);
}

pub(crate) fn browser_viewport() -> egui::ViewportId {
    egui::ViewportId::from_hash_of("patch_browser_window")
}

mod controls;
pub(crate) use controls::fitted;
mod layout;
pub(crate) use layout::pane;
pub(crate) mod navigation;
pub(crate) mod row_colors;
mod rows;
pub(crate) use rows::{cell_response, hover_tooltip, paint_cell};
mod status;
#[cfg(test)]
mod tests;

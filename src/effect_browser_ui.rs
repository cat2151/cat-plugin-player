//! Independent effect browser viewport, laid out like the patch browser.
use crate::{
    App,
    effect_browser::EffectBrowser,
    i18n::{render, t},
    patch_browser_ui::{editing_text, fitted, navigation, pane},
    status_line::StatusLine,
};
use eframe::egui::{self, Color32, Key};

/// What the window needs from the rest of the app, read before it is drawn.
pub(crate) struct View<'a> {
    /// `(id, label)` of every connected effect, in chain order.
    pub slots: Vec<(i32, String)>,
    /// Plugins the target slot cannot use because another slot holds them.
    pub taken: Vec<String>,
    pub loading: bool,
    pub busy: bool,
    pub status: &'a StatusLine,
    /// Success text, so words in a preset name are not read as failures.
    pub success: Option<StatusLine>,
}

impl App {
    pub(crate) fn effect_browser_ui(&mut self, ctx: &egui::Context) {
        if !self.effect_browser.open {
            return;
        }
        let focus = self.take_browser_focus(crate::cli::Browser::Effect)
            || crate::command_palette::take_focus(ctx, crate::command_palette::Screen::Effect);
        let palette_commands =
            crate::command_palette::commands(self, crate::command_palette::Screen::Effect);
        let palette_allowed =
            crate::command_palette::allowed(self, crate::command_palette::Screen::Effect);
        let target = self.effect_browser.target;
        let slots: Vec<_> = self
            .instances
            .iter()
            .filter(|instance| instance.kind == crate::plugin_list::PluginKind::Effect)
            .map(|instance| (instance.id, instance.label.clone()))
            .collect();
        let taken = self
            .effect_browser
            .candidates
            .iter()
            .map(|candidate| candidate.plugin_id.clone())
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .filter(|id| self.effect_plugin_taken(id, target))
            .collect();
        let view = View {
            slots,
            taken,
            loading: self.effect_catalog.loading(),
            busy: self.effect_browser.desired.is_some() || self.effect_preparation.busy(),
            status: &self.status,
            success: self.effect_browser.applied_in_target().map(|applied| {
                StatusLine::new(
                    "status_effect_applied",
                    &[("preset", &applied.preset.display)],
                )
            }),
        };
        let master = self.selecting_master();
        let mut builder = egui::ViewportBuilder::default()
            .with_title(if master {
                "Browse master effects"
            } else {
                "Browse effects"
            })
            .with_inner_size([1100.0, 750.0])
            .with_min_inner_size([360.0, 420.0])
            .with_maximized(true);
        if focus {
            builder = builder.with_active(true);
        }
        if self.effect_browser.window_position.is_none() {
            self.effect_browser.window_position =
                ctx.input(|input| input.viewport().outer_rect.map(|rect| rect.min));
        }
        if let Some(position) = self.effect_browser.window_position {
            builder = builder.with_position(position);
        }
        let browser = &mut self.effect_browser;
        let selecting = self.selection.is_some();
        let exits = selecting || self.resident.is_some();
        let selection_error = selecting.then(|| self.config_error.clone()).flatten();
        let browser_only = self
            .selection
            .as_ref()
            .is_some_and(|s| s.browser_only.is_some());
        let mut action = None;
        let mut exit_selection = false;
        ctx.show_viewport_immediate(viewport(), builder, |ui, _class| {
            let ctx = &ui.ctx().clone();
            self.catalog_startup.observe_activity(ctx);
            let palette_input = crate::command_palette::begin(
                ctx,
                palette_commands.clone(),
                palette_allowed && !crate::help_overlay::is_open(ctx),
            );
            crate::help_overlay::show(ctx, crate::help_overlay::Page::Effect);
            if focus {
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            }
            crate::selection::show_error(ui, selection_error.as_deref());
            action = crate::selection_ui::toolbar(ui, browser_only, master);
            if exits && crate::selection::exit_key(ctx) {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                exit_selection = true;
                return;
            }
            browser.show(ui, &view);
            crate::command_palette::end(ctx, palette_input);
            // The live Host dispatcher remains in the root main-thread update.
            ctx.request_repaint_after_for(
                std::time::Duration::from_millis(50),
                egui::ViewportId::ROOT,
            );
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        });
        if exit_selection {
            self.browser_exit_requested();
        }
        if std::mem::take(&mut self.effect_browser.favorite_requested)
            && let Some(id) = self
                .effect_browser
                .target
                .filter(|id| self.effect_ids().contains(id))
        {
            self.add_favorite(id);
        }
        self.selection_browser_closed(crate::cli::Browser::Effect);
        self.selection_action(action, ctx);
    }
}

impl EffectBrowser {
    fn show(&mut self, ui: &mut egui::Ui, view: &View) {
        let ctx = &ui.ctx().clone();
        if ctx.input(|input| input.viewport().close_requested()) {
            self.close();
            return;
        }
        let editing_before = editing_text(ctx);
        crate::japanese_font::add_for_text(ctx, &self.query);
        status_panel(ui, view);
        egui::CentralPanel::default().show(ui, |ui| {
            if view.loading {
                ui.label(t("effect_preparing_catalog"));
            } else if self.candidates.is_empty() {
                ui.label(t("effect_none_installed"));
            } else {
                self.toolbar(ui, view);
                self.panes(ui, view);
            }
        });
        if self.solo_draft.is_some() {
            self.solo_overlay(ctx);
            return;
        }
        if !editing_before && !editing_text(ctx) {
            self.keys(ctx);
        }
        if ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, Key::Escape)) {
            self.close();
        }
    }

    fn toolbar(&mut self, ui: &mut egui::Ui, view: &View) {
        let mut changed = false;
        ui.horizontal(|ui| {
            let height = 24.0;
            let target_width = 220.0_f32.min(ui.available_width() * 0.35);
            let random_width = fitted(ui, t("patch_random"), 62.0);
            let solo_width = fitted(ui, t("patch_solo_mute"), 84.0);
            let search_width = (ui.available_width()
                - target_width
                - random_width
                - solo_width
                - 3.0 * ui.spacing().item_spacing.x)
                .max(1.0);
            let search = ui.add_sized(
                [search_width, height],
                egui::TextEdit::singleline(&mut self.query)
                    .id(egui::Id::unique("effect_browser_search"))
                    .hint_text(t("effect_search_hint"))
                    .desired_width(search_width),
            );
            changed = search.changed();
            let label = |target: Option<i32>| {
                target
                    .and_then(|id| {
                        let at = view.slots.iter().position(|(slot, _)| *slot == id)?;
                        let slot = (at + 1).to_string();
                        let name = &view.slots[at].1;
                        Some(render("effect_replace", &[("slot", &slot), ("name", name)]))
                    })
                    .unwrap_or_else(|| t("effect_add_new").into())
            };
            egui::ComboBox::from_id_salt("effect_browser_target")
                .width(target_width)
                .selected_text(label(self.target))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.target, None, label(None));
                    for &(id, _) in &view.slots {
                        ui.selectable_value(&mut self.target, Some(id), label(Some(id)));
                    }
                })
                .response
                .on_hover_text(t("effect_target_tip"));
            let solo = ui
                .add_sized(
                    [solo_width, height],
                    egui::Button::new(t("patch_solo_mute")),
                )
                .on_hover_text(t("effect_solo_mute_tip"));
            if solo.clicked() {
                self.solo_draft = Some(self.query.clone());
            }
            let random = ui
                .add_enabled_ui(!self.results.is_empty(), |ui| {
                    ui.add_sized([random_width, height], egui::Button::new(t("patch_random")))
                })
                .inner
                .on_hover_text(t("effect_random_tip"));
            if random.clicked() {
                self.select_random();
            }
            #[cfg(test)]
            ui.ctx().data_mut(|data| {
                data.insert_temp(
                    egui::Id::unique("effect_browser_toolbar"),
                    [search.rect, solo.rect, random.rect],
                )
            });
        });
        if changed {
            self.filter(true);
        }
        if let Some(error) = &self.error {
            ui.colored_label(
                Color32::YELLOW,
                render("patch_invalid_search", &[("error", error)]),
            );
        }
    }

    fn panes(&mut self, ui: &mut egui::Ui, view: &View) {
        let area = ui.available_rect_before_wrap();
        let gap = ui.spacing().item_spacing.x;
        let left_width = (area.width() * 0.24).clamp(112.0, 240.0);
        let left = egui::Rect::from_min_size(area.min, egui::vec2(left_width, area.height()));
        let right = egui::Rect::from_min_max(egui::pos2(left.max.x + gap, area.min.y), area.max);
        let category_height = (area.height() * 0.42).min(210.0);
        let category =
            egui::Rect::from_min_size(left.min, egui::vec2(left.width(), category_height));
        let kind = egui::Rect::from_min_max(egui::pos2(left.min.x, category.max.y + gap), left.max);
        let mut chosen = None;
        pane(ui, category, t("effect_pane_category"), |ui| {
            chosen = choice(ui, "effect_categories", &self.categories, self.category);
        });
        if let Some(index) = chosen {
            self.choose_category(index);
        }
        let mut chosen = None;
        pane(ui, kind, t("effect_pane_kind"), |ui| {
            chosen = choice(ui, "effect_kinds", &self.kinds, self.kind);
        });
        if let Some(index) = chosen {
            self.choose_kind(index);
        }
        pane(ui, right, t("effect_pane_effects"), |ui| {
            self.rows(ui, view)
        });
        ui.advance_cursor_after_rect(area);
    }

    fn keys(&mut self, ctx: &egui::Context) {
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
            ctx.memory_mut(|memory| {
                memory.request_focus(egui::Id::unique("effect_browser_search"))
            });
            return;
        }
        if crate::playback_ui::take_favorite_shortcut(ctx, true) {
            self.favorite_requested = true;
        }
        if ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, Key::R)) {
            self.select_random();
        }
        if ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, Key::W)) {
            self.fit_columns = !self.fit_columns;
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
        }
    }
}

/// A list pane of names; returns the clicked index when it differs from `current`.
fn choice(ui: &mut egui::Ui, id: &str, names: &[String], current: usize) -> Option<usize> {
    let mut chosen = None;
    egui::ScrollArea::vertical()
        .id_salt(id)
        .max_height(ui.available_height())
        .show(ui, |ui| {
            for (index, name) in names.iter().enumerate() {
                crate::japanese_font::add_for_text(ui.ctx(), name);
                if ui.selectable_label(current == index, name).clicked() && current != index {
                    chosen = Some(index);
                }
            }
        });
    chosen
}

/// Loading progress and failures; ordinary success needs no footer.
fn status_panel(ui: &mut egui::Ui, view: &View) {
    let ctx = &ui.ctx().clone();
    let progress = view
        .status
        .key()
        .is_some_and(|key| ["status_effect_preparing", "status_effect_loading"].contains(&key));
    let english = view.status.english();
    let message = view
        .success
        .as_ref()
        .and_then(|success| english.strip_prefix(success.english()))
        .unwrap_or(english)
        .to_ascii_lowercase();
    let warning = !progress
        && ["failed", "unavailable", "error", "no audio"]
            .iter()
            .any(|term| message.contains(term));
    if !view.busy && !warning {
        return;
    }
    let status = view.status.as_str();
    crate::japanese_font::add_for_text(ctx, status);
    egui::Panel::bottom("effect_browser_status").show(ui, |ui| {
        let text = if warning {
            egui::RichText::new(status).color(Color32::YELLOW)
        } else {
            egui::RichText::new(status)
        };
        ui.add(egui::Label::new(text).truncate())
            .on_hover_text(status);
    });
}

pub(crate) fn viewport() -> egui::ViewportId {
    egui::ViewportId::from_hash_of("effect_browser_window")
}

mod controls;
mod label;
mod rows;
#[cfg(test)]
mod tests;

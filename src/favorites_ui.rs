//! Central favorite/plugin tabs and the favorite naming dialog.
use crate::status_line::StatusLine;
use crate::{
    App,
    i18n::{render, t},
    plugin_list::PluginKind,
};
use eframe::egui;

mod menu;
mod settings;

#[cfg(test)]
#[path = "library_ui_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "favorites_order_ui_tests.rs"]
mod order_tests;

// Paint behind the whole row without making its menu or metadata clickable.
pub(super) fn library_row<R>(
    ui: &mut egui::Ui,
    selected: bool,
    enabled: bool,
    contents: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<R> {
    let background = ui.painter().add(egui::Shape::Noop);
    let row = ui.horizontal(|ui| {
        ui.set_min_width(ui.available_width());
        contents(ui)
    });
    let hovered = enabled && row.response.contains_pointer();
    let fill = if selected {
        let fill = ui.visuals().selection.bg_fill;
        if hovered {
            fill.linear_multiply(1.2)
        } else {
            fill
        }
    } else if hovered {
        ui.visuals().widgets.hovered.weak_bg_fill
    } else {
        egui::Color32::TRANSPARENT
    };
    ui.painter().set(
        background,
        egui::Shape::rect_filled(row.response.rect, 4.0, fill),
    );
    row
}

impl App {
    pub(crate) fn library_panel(&mut self, ui: &mut egui::Ui) {
        let ctx = &ui.ctx().clone();
        let editing_before = crate::patch_browser_ui::editing_text(ctx);
        let mut load_plugin = None;
        let mut load_favorite = None;
        let mut remove_effect = None;
        let mut delete = None;
        let mut rename = None;
        let mut move_favorite = None;
        let mut sort_favorites = false;
        ui.scope(|ui| {
            // Reserve a fixed gutter so the scrollbar cannot cover row actions.
            ui.style_mut().spacing.scroll = egui::style::ScrollStyle {
                bar_width: 10.0,
                ..egui::style::ScrollStyle::solid()
            };
            let previous_tab = (self.favorites.show, self.favorites.show_history);
            ui.horizontal(|ui| {
                menu::tabs(ui, &mut self.favorites);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let asked = menu::settings(
                        ui,
                        menu::Settings {
                            favorites_tab: self.favorites.show && !self.favorites.show_history,
                            can_sort: self.can_sort_favorites(),
                            can_rescan: self.can_rescan(),
                            can_rebuild: self.can_rebuild_patch_catalog(),
                            prefer_clap: self.prefer_clap,
                            reorder_mode: &mut self.favorites.reorder_mode,
                            closed: self.dock.closed(),
                            can_pick_layout: self.dock.can_pick_layout(),
                        },
                    );
                    sort_favorites |= asked.sort;
                    if let Some(prefer_clap) = asked.prefer_clap {
                        self.set_prefer_clap(prefer_clap);
                    }
                    self.confirm_rescan |= asked.rescan;
                    if asked.rebuild {
                        self.rebuild_patch_catalog(ui.ctx());
                    }
                    if let Some(pane) = asked.pane {
                        self.dock.ask(pane);
                    }
                    if let Some(list) = asked.layout_list {
                        self.dock.ask_pick_layout(list);
                    }
                });
            });
            if (self.favorites.show, self.favorites.show_history) != previous_tab {
                self.save_library_tab();
            }
            ui.horizontal(|ui| {
                ui.label(t("library_filter"));
                ui.add(
                    egui::TextEdit::singleline(&mut self.filter)
                        .id(egui::Id::unique("library_filter"))
                        .desired_width(ui.available_width()),
                );
            });
            if !self.status.is_empty() {
                ui.label(self.status.as_str());
            }
            if let Some(error) = &self.plugin_icons.error {
                ui.colored_label(egui::Color32::YELLOW, error);
            }
            ui.separator();
            let filter = self.filter.to_lowercase();
            let can_load = !self.actions_busy() && !self.scanning && !self.restoring;
            let has_instrument = self.instrument_id().is_some();
            if self.favorites.show {
                if let Some(error) = &self.favorites.error {
                    ui.colored_label(egui::Color32::YELLOW, error);
                } else if !self.favorites.show_history
                    && !self
                        .favorites
                        .library
                        .entries
                        .iter()
                        .any(|entry| entry.favorite)
                {
                    ui.label(t("library_no_favorites"));
                }
                let history = self.favorites.show_history;
                let mut entries: Vec<_> = self
                    .favorites
                    .library
                    .entries
                    .iter()
                    .filter(|entry| !self.selecting_master() || entry.effect)
                    .filter(|entry| {
                        if history {
                            entry.history
                        } else {
                            entry.favorite
                        }
                    })
                    .collect();
                if history {
                    entries.sort_by_key(|entry| std::cmp::Reverse(entry.registered_at));
                    ctx.request_repaint_after(std::time::Duration::from_secs(1));
                    if entries.is_empty() {
                        ui.label(t("library_no_history"));
                    }
                }
                let mut matches = 0;
                egui::ScrollArea::vertical()
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for (position, favorite) in entries.iter().enumerate() {
                            let kind = if favorite.effect {
                                PluginKind::Effect
                            } else {
                                PluginKind::Instrument
                            };
                            let description = format!(
                                "{} | {} | {}",
                                favorite.plugin.name,
                                favorite.plugin.format,
                                kind.text()
                            );
                            let description =
                                favorite
                                    .preset_name
                                    .as_ref()
                                    .map_or(description.clone(), |name| {
                                        render(
                                            "library_preset",
                                            &[("description", &description), ("name", name)],
                                        )
                                    });
                            if !favorite.matches_filter(&filter) {
                                continue;
                            }
                            matches += 1;
                            let selected = self.favorites.active.iter().any(|(instance, id)| {
                                id == &favorite.id
                                    && self.instances.iter().any(|i| i.id == *instance)
                            });
                            let connected_id = self
                                .favorites
                                .active
                                .iter()
                                .find(|(instance, id)| {
                                    favorite.effect
                                        && id == &favorite.id
                                        && self.instances.iter().any(|i| {
                                            i.id == *instance && i.kind == PluginKind::Effect
                                        })
                                })
                                .map(|(instance, _)| *instance);
                            let connected_effect = connected_id.is_some();
                            let enabled = can_load
                                && (connected_effect || !favorite.effect || has_instrument);
                            let action = t(if connected_effect {
                                "library_remove_connected"
                            } else {
                                "library_restore"
                            });
                            let tooltip = format!("{}\n{}\n{action}", favorite.name, description);
                            let disabled_reason = t(if !can_load {
                                "library_wait"
                            } else {
                                "library_load_instrument_first"
                            });
                            let mut clicked = false;
                            ui.push_id(&favorite.id, |ui| {
                                library_row(ui, selected, enabled, |ui| {
                                    clicked |= ui
                                        .add_enabled_ui(enabled, |ui| {
                                            self.plugin_icons.button(
                                                ui,
                                                &favorite.plugin,
                                                &self.config_path,
                                            )
                                        })
                                        .inner
                                        .on_hover_text(&tooltip)
                                        .on_disabled_hover_text(disabled_reason)
                                        .clicked();
                                    ui.colored_label(
                                        kind.color(ui.visuals().dark_mode),
                                        kind.text(),
                                    );
                                    ui.allocate_ui_with_layout(
                                        egui::vec2(
                                            ui.available_width(),
                                            ui.spacing().interact_size.y,
                                        ),
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if !history {
                                                ui.menu_button("...", |ui| {
                                                    if ui.button(t("library_rename")).clicked() {
                                                        rename = Some((
                                                            favorite.id.clone(),
                                                            favorite.name.clone(),
                                                        ));
                                                        ui.close();
                                                    }
                                                    if ui.button(t("library_delete")).clicked() {
                                                        delete = Some(favorite.id.clone());
                                                        ui.close();
                                                    }
                                                });
                                                if self.favorites.reorder_mode {
                                                    let can_move = self.filter.is_empty()
                                                        && can_load
                                                        && self.favorites.error.is_none();
                                                    if ui
                                                        .add_enabled(
                                                            can_move
                                                                && position + 1 < entries.len(),
                                                            egui::Button::new(t("library_down")),
                                                        )
                                                        .on_hover_text(t("library_down_tip"))
                                                        .clicked()
                                                    {
                                                        move_favorite =
                                                            Some((favorite.id.clone(), false));
                                                    }
                                                    if ui
                                                        .add_enabled(
                                                            can_move && position > 0,
                                                            egui::Button::new(t("library_up")),
                                                        )
                                                        .on_hover_text(t("library_up_tip"))
                                                        .clicked()
                                                    {
                                                        move_favorite =
                                                            Some((favorite.id.clone(), true));
                                                    }
                                                }
                                            }
                                            if history {
                                                ui.label(crate::history::age(
                                                    favorite.registered_at,
                                                    crate::history::now(),
                                                ))
                                                .on_hover_text(t("library_age_tip"));
                                            }
                                            let width = ui.available_width();
                                            let details_width =
                                                if width >= 300.0 { width * 0.35 } else { 0.0 };
                                            if details_width > 0.0 {
                                                ui.add_sized(
                                                    [details_width, ui.spacing().interact_size.y],
                                                    egui::Label::new(
                                                        egui::RichText::new(&description)
                                                            .small()
                                                            .weak(),
                                                    )
                                                    .truncate(),
                                                )
                                                .on_hover_text(&description);
                                            }
                                            let response = ui
                                                .add_enabled_ui(enabled, |ui| {
                                                    ui.add_sized(
                                                        [
                                                            ui.available_width(),
                                                            ui.spacing().interact_size.y,
                                                        ],
                                                        egui::Button::new(&favorite.name)
                                                            .frame(false)
                                                            .truncate(),
                                                    )
                                                })
                                                .inner;
                                            clicked |= response
                                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                                .on_hover_text(&tooltip)
                                                .on_disabled_hover_text(disabled_reason)
                                                .clicked();
                                        },
                                    );
                                });
                                if connected_effect {
                                    ui.colored_label(
                                        kind.color(ui.visuals().dark_mode),
                                        t(if self.effect_bypassed {
                                            "library_connected_bypassed"
                                        } else {
                                            "library_connected"
                                        }),
                                    );
                                }
                            });
                            if clicked {
                                if connected_effect {
                                    remove_effect = connected_id;
                                } else {
                                    load_favorite = Some(favorite.id.clone());
                                }
                            }
                        }
                        if matches == 0 && !self.favorites.library.entries.is_empty() {
                            ui.label(t(if history {
                                "library_no_matching_history"
                            } else {
                                "library_no_matching_favorites"
                            }));
                        }
                    });
            } else {
                egui::ScrollArea::vertical()
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let (plugin, effect) = self.plugins_list(ui, &filter, can_load);
                        load_plugin = plugin;
                        remove_effect = effect;
                    });
            }
        });
        self.library_shortcuts(ctx, editing_before);
        if let Some(i) = load_plugin {
            self.load_plugin(i);
        }
        if let Some(id) = load_favorite {
            self.load_favorite(&id);
        }
        if let Some(id) = remove_effect {
            self.remove_plugin(id);
        }
        if let Some(id) = delete {
            self.delete_favorite(&id);
        }
        if let Some(rename) = rename {
            self.favorites.rename = Some(rename);
        }
        if sort_favorites || move_favorite.is_some() {
            let result = self
                .config_path
                .as_ref()
                .map_err(Clone::clone)
                .and_then(|path| {
                    if let Some((id, up)) = move_favorite {
                        self.favorites.library.move_favorite(path, &id, up)
                    } else {
                        self.favorites.library.sort_favorites_by_plugin(path)
                    }
                });
            self.status = match result {
                Ok(()) => StatusLine::new("library_order_saved", &[]),
                Err(error) => StatusLine::new("library_order_error", &[("error", &error)]),
            };
        }
        self.favorite_name_dialog(ctx);
        self.rescan_confirmation(ctx);
    }
}

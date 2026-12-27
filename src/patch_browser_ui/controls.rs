//! Compact toolbar and child overlays, with isolated input and batched conditions.
use super::*;

impl Browser {
    pub(super) fn controls(&mut self, ui: &mut egui::Ui) {
        let mut changed = false;
        ui.horizontal(|ui| {
            let height = 24.0;
            let solo_width = fitted(ui, t("patch_solo_mute"), 84.0);
            let random_width = fitted(ui, t("patch_random"), 62.0);
            let menu_width = 28.0;
            let search_width = (ui.available_width()
                - solo_width
                - random_width
                - menu_width
                - 3.0 * ui.spacing().item_spacing.x)
                .max(1.0);
            let search = ui.add_sized(
                [search_width, height],
                egui::TextEdit::singleline(&mut self.query)
                    .id(egui::Id::unique("patch_browser_search"))
                    .hint_text(t("patch_search_hint"))
                    .desired_width(search_width),
            );
            changed = search.changed();
            // One target covers the complete instrument control group.
            let names = &self.snapshot.as_ref().unwrap().instrument_names;
            let active: Vec<_> = names
                .iter()
                .filter_map(|name| {
                    let mode = plugin_mode(&self.query, &cmrt_patches::plugin_slug(name))?;
                    Some(format!("{name} {}", mode_text(mode)))
                })
                .collect();
            let summary = if active.is_empty() {
                t("patch_instruments").into()
            } else {
                render("patch_instruments_active", &[("modes", &active.join(", "))])
            };
            let solo = ui
                .add_sized(
                    [solo_width, height],
                    egui::Button::new(t("patch_solo_mute")),
                )
                .on_hover_text(render("patch_solo_mute_tip", &[("summary", &summary)]));
            if solo.clicked() {
                self.solo_draft = Some(self.query.clone());
            }
            let random = ui
                .add_enabled_ui(self.error.is_none() && !self.results.is_empty(), |ui| {
                    ui.add_sized([random_width, height], egui::Button::new(t("patch_random")))
                })
                .inner
                .on_hover_text(t("patch_random_tip"));
            if random.clicked() {
                self.select_random();
            }
            let menu = ui
                .add_sized([menu_width, height], crate::hamburger::button())
                .on_hover_text(t("patch_conditions"));
            if menu.clicked() {
                self.condition_menu = true;
            }
            #[cfg(test)]
            ui.ctx().data_mut(|data| {
                data.insert_temp(
                    egui::Id::unique("browser_toolbar"),
                    [search.rect, solo.rect, random.rect, menu.rect],
                )
            });
        });
        if let Some(error) = &self.error {
            ui.colored_label(
                Color32::YELLOW,
                render("patch_invalid_search", &[("error", error)]),
            );
        }
        self.panes(ui, changed);
    }

    pub(super) fn solo_overlay(&mut self, ctx: &egui::Context) {
        // Taken before the widgets draw, so a focused Solo/Mute toggle never also sees Enter.
        let mut accept =
            ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, Key::Enter));
        // As in the original TUI, a letter applies at once: a-z Solo, Shift+A-Z Mute.
        if let Some(menu) = self.snapshot.as_ref().map(|snapshot| &snapshot.plugin_menu)
            && let Some((slug, mode)) = ctx.input_mut(|input| take_plugin_letter(input, menu))
        {
            let draft = self.solo_draft.as_mut().unwrap();
            *draft = toggle_plugin_term(draft, &slug, mode);
            accept = true;
        }
        let response = egui::Modal::new(egui::Id::unique("browser_solo_mute")).show(ctx, |ui| {
            ui.set_width((ctx.content_rect().width() - 60.0).clamp(240.0, 550.0));
            ui.heading(t("patch_instruments"));
            ui.label(t("patch_solo_mute_click"));
            ui.label(t("patch_solo_mute_keys"));
            if let Some(snapshot) = &self.snapshot {
                // Names take only their own width so each mode stays next to its plugin.
                let font = egui::TextStyle::Body.resolve(ui.style());
                let longest = snapshot
                    .instrument_names
                    .iter()
                    .map(|name| {
                        ui.fonts_mut(|fonts| {
                            fonts
                                .layout_no_wrap(name.clone(), font.clone(), Color32::PLACEHOLDER)
                                .size()
                                .x
                        })
                    })
                    .fold(0.0, f32::max);
                egui::ScrollArea::vertical()
                    .max_height((ctx.content_rect().height() - 190.0).max(80.0))
                    .show(ui, |ui| {
                        for name in &snapshot.instrument_names {
                            let slug = cmrt_patches::plugin_slug(name);
                            let letter = snapshot
                                .plugin_menu
                                .items()
                                .iter()
                                .find(|item| item.slug == slug)
                                .map_or(' ', |item| item.key);
                            ui.horizontal(|ui| {
                                ui.monospace(letter.to_string());
                                let width = longest.min(ui.available_width() - 100.0);
                                ui.allocate_ui_with_layout(
                                    egui::vec2(width, 22.0),
                                    egui::Layout::left_to_right(egui::Align::Center),
                                    |ui| {
                                        ui.set_min_width(width);
                                        ui.add(egui::Label::new(name).truncate());
                                    },
                                );
                                for mode in [PluginMode::Solo, PluginMode::Mute] {
                                    let draft = self.solo_draft.as_mut().unwrap();
                                    if ui
                                        .selectable_label(
                                            plugin_mode(draft, &slug) == Some(mode),
                                            mode_text(mode),
                                        )
                                        .clicked()
                                    {
                                        *draft = toggle_plugin_term(draft, &slug, mode);
                                    }
                                }
                            });
                        }
                    });
            }
            accept |= ui.button(t("patch_ok")).clicked();
        });
        if response.should_close() {
            self.solo_draft = None;
        } else if accept {
            self.query = self.solo_draft.take().unwrap();
            self.filter(true);
        }
    }

    pub(super) fn conditions_menu(&mut self, ctx: &egui::Context) {
        let response =
            egui::Modal::new(egui::Id::unique("browser_conditions_menu")).show(ctx, |ui| {
                ui.heading(t("patch_conditions"));
                ui.label(t("patch_conditions_all"));
                let writable = self.store.as_ref().is_some_and(|store| store.writable());
                if ui
                    .add_enabled(
                        writable && self.error.is_none() && !self.query.trim().is_empty(),
                        egui::Button::new(t("patch_conditions_save")),
                    )
                    .clicked()
                {
                    let role = FilterGroup::ALL[self.role]
                        .role()
                        .unwrap_or(cmrt_patches::PatchRole::Etc);
                    let store = self.store.as_mut().unwrap();
                    let mut presets = store.presets.clone();
                    presets.push((role.key().into(), self.query.clone()));
                    if store.replace(presets) {
                        self.rebuild_conditions();
                        self.condition_menu = false;
                    }
                }
                if let Some(error) = self.store.as_ref().and_then(|store| store.error.as_ref()) {
                    ui.colored_label(Color32::YELLOW, error);
                }
                ui.label(t("patch_conditions_delete_hint"));
            });
        if response.should_close() {
            self.condition_menu = false;
        }
    }
}

fn mode_text(mode: PluginMode) -> &'static str {
    match mode {
        PluginMode::Solo => t("patch_solo"),
        PluginMode::Mute => t("patch_mute"),
    }
}

/// `min`, or wider when the button text needs it.
pub(crate) fn fitted(ui: &egui::Ui, text: &str, min: f32) -> f32 {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let width = ui.fonts_mut(|fonts| {
        (fonts.layout_no_wrap(text.to_owned(), font, Color32::PLACEHOLDER))
            .size()
            .x
    });
    min.max(width + 2.0 * ui.spacing().button_padding.x)
}

/// Takes the first letter that names a listed plugin; other letters stay unread.
fn take_plugin_letter(
    input: &mut egui::InputState,
    menu: &PluginMenu,
) -> Option<(String, PluginMode)> {
    let mut chosen = None;
    input.events.retain(|event| {
        let egui::Event::Key {
            key,
            pressed: true,
            repeat: false,
            modifiers,
            ..
        } = event
        else {
            return true;
        };
        let mode = if modifiers.is_none() {
            PluginMode::Solo
        } else if *modifiers == egui::Modifiers::SHIFT {
            PluginMode::Mute
        } else {
            return true;
        };
        let [letter] = key.name().as_bytes() else {
            return true;
        };
        let letter = letter.to_ascii_lowercase() as char;
        match menu.items().iter().find(|item| item.key == letter) {
            Some(item) if chosen.is_none() => {
                chosen = Some((item.slug.clone(), mode));
                false
            }
            _ => true,
        }
    });
    chosen
}

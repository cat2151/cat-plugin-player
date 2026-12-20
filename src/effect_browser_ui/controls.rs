use super::*;
use cmrt_patch_select::plugin_menu::{PluginMode, plugin_mode, toggle_plugin_term};
use std::collections::{BTreeMap, BTreeSet};

struct PluginItem {
    name: String,
    slug: String,
    key: char,
}

impl EffectBrowser {
    pub(super) fn solo_overlay(&mut self, ctx: &egui::Context) {
        let plugins = self.plugins();
        let cancel = ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, Key::Escape));
        let mut accept =
            ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, Key::Enter));
        if let Some((slug, mode)) = ctx.input_mut(|input| take_plugin_letter(input, &plugins)) {
            let draft = self.solo_draft.as_mut().unwrap();
            *draft = toggle_plugin_term(draft, &slug, mode);
            accept = true;
        }
        let response =
            egui::Modal::new(egui::Id::unique("effect_browser_solo_mute")).show(ctx, |ui| {
                ui.set_width((ctx.content_rect().width() - 60.0).clamp(240.0, 550.0));
                ui.heading("Effects: Solo / Mute");
                ui.label(
                "Click an active mode again to return to normal. OK (Enter) applies all changes.",
            );
                ui.label("Key: a-z Solo, Shift+A-Z Mute; applies at once.");
                let font = egui::TextStyle::Body.resolve(ui.style());
                let longest = plugins
                    .iter()
                    .map(|plugin| {
                        ui.fonts_mut(|fonts| {
                            fonts
                                .layout_no_wrap(
                                    plugin.name.clone(),
                                    font.clone(),
                                    Color32::PLACEHOLDER,
                                )
                                .size()
                                .x
                        })
                    })
                    .fold(0.0, f32::max);
                egui::ScrollArea::vertical()
                    .max_height((ctx.content_rect().height() - 190.0).max(80.0))
                    .show(ui, |ui| {
                        for plugin in &plugins {
                            ui.horizontal(|ui| {
                                ui.monospace(plugin.key.to_string());
                                let width = longest.min(ui.available_width() - 100.0);
                                ui.allocate_ui_with_layout(
                                    egui::vec2(width, 22.0),
                                    egui::Layout::left_to_right(egui::Align::Center),
                                    |ui| {
                                        ui.set_min_width(width);
                                        ui.add(egui::Label::new(&plugin.name).truncate());
                                    },
                                );
                                for (label, mode) in
                                    [("Solo", PluginMode::Solo), ("Mute", PluginMode::Mute)]
                                {
                                    let draft = self.solo_draft.as_mut().unwrap();
                                    if ui
                                        .selectable_label(
                                            plugin_mode(draft, &plugin.slug) == Some(mode),
                                            label,
                                        )
                                        .clicked()
                                    {
                                        *draft = toggle_plugin_term(draft, &plugin.slug, mode);
                                    }
                                }
                            });
                        }
                    });
                accept |= ui.button("OK").clicked();
            });
        if response.should_close() || cancel {
            self.solo_draft = None;
        } else if accept {
            self.query = self.solo_draft.take().unwrap();
            self.filter(true);
        }
    }

    fn plugins(&self) -> Vec<PluginItem> {
        let names: BTreeSet<_> = self
            .candidates
            .iter()
            .map(|candidate| candidate.plugin_name.as_str())
            .collect();
        let mut by_slug = BTreeMap::new();
        for name in names {
            by_slug
                .entry(cmrt_patches::plugin_slug(name))
                .or_insert_with(|| name.to_owned());
        }
        let mut taken = BTreeSet::new();
        let mut plugins: Vec<_> = by_slug
            .into_iter()
            .filter_map(|(slug, name)| {
                let key = slug.chars().find(|character| {
                    character.is_ascii_lowercase() && !taken.contains(character)
                })?;
                taken.insert(key);
                Some(PluginItem { name, slug, key })
            })
            .collect();
        plugins.sort_by(|left, right| left.name.cmp(&right.name));
        plugins
    }
}

fn take_plugin_letter(
    input: &mut egui::InputState,
    plugins: &[PluginItem],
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
        match plugins.iter().find(|plugin| plugin.key == letter) {
            Some(plugin) if chosen.is_none() => {
                chosen = Some((plugin.slug.clone(), mode));
                false
            }
            _ => true,
        }
    });
    chosen
}

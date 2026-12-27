//! Session ownership, state persistence and changes to a stopped audio chain.
#[cfg(test)]
use crate::audio;
use crate::status_line::StatusLine;
use crate::{App, config, plugin_list::PluginKind};
#[path = "session_voice.rs"]
mod voice;

#[cfg(test)]
#[path = "session_headless.rs"]
pub(crate) mod headless;
#[cfg(test)]
#[path = "session_route_trace.rs"]
pub(crate) mod route_trace;

impl App {
    pub(crate) fn instrument_id(&self) -> Option<i32> {
        self.instances
            .iter()
            .find(|i| i.kind == PluginKind::Instrument)
            .map(|i| i.id)
    }

    pub(crate) fn effect_id(&self) -> Option<i32> {
        self.instances
            .iter()
            .find(|i| i.kind == PluginKind::Effect)
            .map(|i| i.id)
    }

    pub(crate) fn effect_ids(&self) -> Vec<i32> {
        self.instances
            .iter()
            .filter(|i| i.kind == PluginKind::Effect)
            .map(|i| i.id)
            .collect()
    }

    pub(crate) fn connected_effect(&self, key: &config::PluginKey) -> Option<i32> {
        self.instances
            .iter()
            .find(|i| {
                i.kind == PluginKind::Effect
                    && i.plugin.format == key.format
                    && i.plugin.id == key.id
            })
            .map(|i| i.id)
    }

    pub(crate) fn routing_label(&self) -> String {
        if self.selecting_master() {
            let mut labels = vec![crate::i18n::t("routing_preview_track")];
            if !self.effect_bypassed {
                labels.extend(
                    self.instances
                        .iter()
                        .filter(|i| i.kind == PluginKind::Effect)
                        .map(|i| i.label.as_str()),
                );
            }
            labels.push(crate::i18n::t("routing_output"));
            return labels.join(" -> ");
        }
        let mut labels: Vec<_> = self
            .instances
            .iter()
            .filter(|i| !self.effect_bypassed || i.kind != PluginKind::Effect)
            .map(|i| i.label.as_str())
            .collect();
        labels.push(crate::i18n::t("routing_output"));
        labels.join(" -> ")
    }

    pub(crate) fn pause_audio(&mut self) {
        #[cfg(test)]
        headless::clear();
        #[cfg(test)]
        route_trace::record("pause");
        for instance in &mut self.instances {
            if let Some(voice) = instance.voice.take() {
                self.sequence_pattern = voice.sequence_pattern();
            }
        }
    }

    pub(crate) fn resume_audio(&mut self) -> Result<(), String> {
        #[cfg(test)]
        route_trace::record("resume");
        let Some(id) = self.instrument_id() else {
            return Ok(());
        };
        #[cfg(test)]
        if headless::enabled() {
            self.prepare_voice(id, &self.effect_ids(), false, None)?;
            return Ok(());
        }
        if self.output.is_none() {
            return Ok(());
        }
        let voice = self.start_voice(id)?;
        self.instances
            .iter_mut()
            .find(|i| i.id == id)
            .unwrap()
            .voice = Some(voice);
        Ok(())
    }

    pub(crate) fn save_session(&mut self) {
        if self.editor_rebuild.is_some() {
            if self.pending.is_some() || self.instrument_id().is_none() {
                return;
            }
            // An explicit patch/favorite may succeed after recovery failed.
            self.editor_rebuild = None;
        }
        // A resident player has no selection until the editor asks, yet its session
        // still starts empty and must not replace the standalone player's.
        if self.selection.is_some() || self.shutdown.selection_requested {
            return;
        }
        if !self.unsafe_state.is_empty()
            || self.preset_change_busy()
            || (self.selected_sequence == crate::SequencePattern::Custom
                && self.mml_input.phrase.is_none())
        {
            return;
        }
        self.selected_sequence = self.sequence_pattern.selection(self.selected_sequence);
        // Removing the source keeps its last identity, so the next launch can
        // still restore the last instrument, as it did before effect routing.
        let last_played = self
            .instances
            .iter()
            .find(|i| i.kind == PluginKind::Instrument)
            .map(|i| i.plugin.clone())
            .or_else(|| self.restored.clone());
        let status = crate::status::Status {
            surge_start_delay: self
                .instrument_id()
                .and_then(|id| self.surge_start_delay.snapshot(id)),
            show_favorites: Some(self.favorites.show),
            show_history: self.favorites.show_history,
            last_played,
            effects: self
                .instances
                .iter()
                .filter(|i| i.kind == PluginKind::Effect)
                .map(|i| i.plugin.clone())
                .collect(),
            effect_bypassed: self.effect_bypassed,
            favorites: crate::status::FavoriteSelection {
                instrument: self.active_favorite_id(PluginKind::Instrument),
                effects: self
                    .instances
                    .iter()
                    .filter(|i| i.kind == PluginKind::Effect)
                    .map(|i| {
                        self.favorites
                            .active
                            .iter()
                            .find(|(id, _)| *id == i.id)
                            .map(|(_, favorite)| favorite.clone())
                            .unwrap_or_default()
                    })
                    .collect(),
                ..Default::default()
            },
            sequence_pattern: self.sequence_pattern,
            selected_sequence: self.sequence_pattern.selection(self.selected_sequence),
            mml: self.mml_input.confirmed.clone(),
            sequence_velocity: self.sequence_velocity,
            sequence_modulation: self.sequence_modulation,
            macro_modulation: self.macro_lane.choices,
            patch_browser: self.patch_browser.saved_filter(),
            effect_browser: self.effect_browser.saved_filter(&self.effect_ids()),
            ..Default::default()
        };
        self.config_error = self
            .config_path
            .as_ref()
            .map_err(Clone::clone)
            .and_then(|path| status.save(path))
            .err()
            .map(|error| crate::i18n::render("status_session_save_failed", &[("error", &error)]));
    }

    fn active_favorite_id(&self, kind: PluginKind) -> Option<String> {
        let instance = self
            .instances
            .iter()
            .find(|instance| instance.kind == kind)?;
        self.favorites
            .active
            .iter()
            .find(|(id, _)| *id == instance.id)
            .map(|(_, favorite)| favorite.clone())
    }

    pub(crate) fn remove_plugin(&mut self, id: i32) -> bool {
        if self.actions_busy() {
            return false;
        }
        if Some(id) == self.instrument_id() {
            self.invalidate_browser_live();
        } else {
            self.patch_browser.requests.invalidate();
        }
        if let Err(error) = self.save_plugin_state(id) {
            let resumed = self.resume_audio();
            self.config_error = Some(crate::i18n::render(
                "status_plugin_state_save_failed",
                &[("error", &error)],
            ));
            self.status = StatusLine::new("status_plugin_kept", &[]);
            if let Err(error) = resumed {
                self.status
                    .push(StatusLine::new("status_no_audio", &[("error", &error)]));
            }
            return false;
        }
        let effects: Vec<_> = self
            .effect_ids()
            .into_iter()
            .filter(|effect| *effect != id)
            .collect();
        let source = self.instrument_id().filter(|source| *source != id);
        let old_bypass = self.effect_bypassed;
        if effects.is_empty() {
            self.effect_bypassed = false;
        }
        let prepared = source
            .map(|source| self.prepare_voice(source, &effects, false, None))
            .transpose();
        let voice = match prepared {
            Ok(voice) => voice.flatten(),
            Err(error) => {
                self.effect_bypassed = old_bypass;
                self.load_failed(StatusLine::new(
                    "status_remove_failed",
                    &[("error", &error)],
                ));
                return false;
            }
        };
        self.instances.retain(|i| i.id != id);
        self.favorites
            .active
            .retain(|(instance, _)| *instance != id);
        self.host.destroy_instance(id);
        self.surge_start_delay.forget(id);
        if let Some(source) = source {
            self.instances
                .iter_mut()
                .find(|i| i.id == source)
                .unwrap()
                .voice = voice;
        }
        self.status = StatusLine::new("status_removed", &[]);
        self.selection_committed();
        self.save_session();
        true
    }

    pub(crate) fn reorder_effect(&mut self, id: i32, target: i32, after: bool) -> bool {
        if self.actions_busy() || self.restoring || id == target {
            return false;
        }
        let mut effects = self.effect_ids();
        let Some(from) = effects.iter().position(|effect| *effect == id) else {
            return false;
        };
        if !effects.contains(&target) {
            return false;
        }
        effects.remove(from);
        let to = effects.iter().position(|effect| *effect == target).unwrap() + usize::from(after);
        effects.insert(to, id);
        if effects == self.effect_ids() {
            return false;
        }
        self.pause_audio();
        let voice = match self
            .instrument_id()
            .map(|source| self.prepare_voice(source, &effects, false, None))
            .transpose()
        {
            Ok(voice) => voice.flatten(),
            Err(error) => {
                self.load_failed(StatusLine::new(
                    "status_reorder_failed",
                    &[("error", &error)],
                ));
                return false;
            }
        };
        self.instances.sort_by_key(|instance| {
            if instance.kind == PluginKind::Instrument {
                0
            } else {
                effects.iter().position(|id| *id == instance.id).unwrap() + 1
            }
        });
        if let Some(source) = self.instrument_id() {
            self.instances
                .iter_mut()
                .find(|i| i.id == source)
                .unwrap()
                .voice = voice;
        }
        self.selection_committed();
        self.save_session();
        true
    }

    pub(crate) fn set_effect_bypass(&mut self, bypass: bool) {
        if self.actions_busy() || self.effect_id().is_none() {
            return;
        }
        self.pause_audio();
        let previous = self.effect_bypassed;
        self.effect_bypassed = bypass;
        if let Err(error) = self.resume_audio() {
            self.effect_bypassed = previous;
            let restored = self.resume_audio();
            self.status = StatusLine::new("status_bypass_failed", &[("error", &error)]);
            if let Err(error) = restored {
                self.status
                    .push(StatusLine::new("status_no_audio", &[("error", &error)]));
            }
            return;
        }
        self.selection_committed();
        self.save_session();
    }
}

impl Drop for App {
    fn drop(&mut self) {
        self.save_on_shutdown();
        self.pause_audio();
        self.clear_retained();
    }
}

#[cfg(test)]
#[path = "session_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "routing_tests.rs"]
mod routing_tests;

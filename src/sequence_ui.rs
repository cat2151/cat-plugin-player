//! Sequence controls independent of their containing panel and placement.
use crate::{App, SequenceModulation, SequencePattern};
use eframe::egui;

mod cc1_pitch;
mod keyboard;
mod rows;
mod value_bar;

pub(crate) use cc1_pitch::{Cc1PitchCache, PatchSource};

/// Selecting a type preserves transport state; Play/Stop changes it explicitly.
fn selected_state(current: SequencePattern, selected: SequencePattern) -> SequencePattern {
    if current == SequencePattern::Off {
        SequencePattern::Off
    } else {
        selected
    }
}

impl App {
    pub(crate) fn sequence_controls(&mut self, ui: &mut egui::Ui) {
        if let Some(selection) = &self.selection {
            let seconds = selection
                .position
                .load(std::sync::atomic::Ordering::Acquire) as f64
                / f64::from(self.sample_rate());
            let seconds = format!("{seconds:.2}");
            ui.label(crate::i18n::render(
                "sequence_smf_loop",
                &[("seconds", &seconds)],
            ));
            return;
        }
        let transport = self.main_transport(ui.ctx());
        if self.drum_kit_active() {
            self.drum_main_controls(ui, &transport);
            return;
        }
        let current = self.sequence_pattern;
        let original = current.selection(self.selected_sequence);
        let original_velocity = self.sequence_velocity;
        let original_modulation = self.sequence_modulation;
        let mut modulation = original_modulation;
        let original_macros = self.macro_lane.choices;
        let mut macro_choices = original_macros;
        let ready = !self.actions_busy() && !self.mml_input.open && !self.browser_open();
        let [next_sequence, next_velocity, next_modulation] =
            [egui::Key::S, egui::Key::V, egui::Key::W]
                .map(|key| ready && self.main_shortcut(ui.ctx(), key));
        if next_modulation {
            self.cc1_pitch_cache.load_on_shortcut();
            modulation = SequenceModulation::adjacent(modulation, true);
        }
        let controls = self.macro_lane.controls.clone();
        if ready
            && controls.targets.iter().any(Option::is_some)
            && self.main_shortcut(ui.ctx(), egui::Key::M)
        {
            SequenceModulation::toggle_sweep(&mut macro_choices, &controls.targets);
        }
        let sweep = Some(SequenceModulation::Sweep);
        let sounding = self.instances.iter().filter_map(|i| i.voice.as_ref()).fold(
            [0; 2],
            |mut notes, voice| {
                let current = voice.current_notes();
                notes[0] |= current[0];
                notes[1] |= current[1];
                notes
            },
        );
        let mut rows = rows::Rows {
            ready,
            phrase: self.mml_input.phrase.as_ref(),
            sounding,
            transport: &transport,
            next_sequence,
            next_velocity,
            controls: &controls,
            sweep_limited: self.current_cc1_modulation(sweep) != sweep,
            values: (self.instances.iter())
                .find_map(|i| i.voice.as_ref().map(|v| v.current_values()))
                .unwrap_or_default(),
            selected: original,
            velocity: original_velocity,
            modulation,
            macros: macro_choices,
            // Saving and rereading the state wait for the drag to end.
            dragging: false,
            dropped: false,
            open_mml: false,
            toggle_playback: false,
        };
        rows::show(ui, &mut rows);
        let rows::Rows {
            selected,
            velocity,
            modulation,
            macros: macro_choices,
            dragging,
            dropped,
            open_mml,
            toggle_playback,
            ..
        } = rows;
        let next = if selected != original {
            selected_state(current, selected)
        } else {
            current
        };

        if !self.actions_busy()
            && (selected != original
                || next != current
                || velocity != original_velocity
                || modulation != original_modulation
                || dropped)
        {
            self.selected_sequence = selected;
            self.sequence_pattern = next;
            self.sequence_velocity = velocity;
            self.sequence_modulation = modulation;
            let sent_modulation = self.current_cc1_modulation(modulation);
            // A choice of "-" shows the value the plugin keeps now.
            self.macro_lane.reread |= modulation != original_modulation && modulation.is_none();
            for instance in &self.instances {
                if let Some(voice) = &instance.voice {
                    if next != current {
                        voice.set_sequence(next);
                    }
                    voice.set_velocity(velocity);
                    voice.set_modulation(sent_modulation);
                }
            }
            if !dragging {
                self.save_session();
            }
        }
        if !self.actions_busy() && macro_choices != original_macros {
            match self.set_macro_choices(macro_choices) {
                Ok(()) if !dragging => self.save_session(),
                Ok(()) => (),
                Err(error) => self.status = error.into(),
            }
        }
        if toggle_playback {
            self.toggle_main_playback();
        }
        if open_mml {
            self.open_mml_editor();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selecting_while_stopped_does_not_start_playback() {
        assert_eq!(
            selected_state(SequencePattern::Off, SequencePattern::GuitarArpeggio),
            SequencePattern::Off
        );
        assert_eq!(
            selected_state(SequencePattern::Steps, SequencePattern::GuitarArpeggio),
            SequencePattern::GuitarArpeggio
        );
    }
}

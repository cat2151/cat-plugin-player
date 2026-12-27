//! The sequence, velocity, CC1 and macro rows, drawn from values the app read beforehand.
use super::keyboard;
use super::value_bar::{drag_bar, value_bar};
use crate::i18n::{render, t};
use crate::playback_transport::Transport;
use crate::plugin_specific::Controls;
use crate::sequence_modulation::{MACRO_HALF_PERIOD_MS, MACROS, MacroTarget};
use crate::timed_sequence::Phrase;
use crate::{SequenceModulation, SequencePattern, SequenceVelocity};
use eframe::egui;
use std::sync::Arc;

/// The dropdowns' longest label is "MML / Chord"; the arrows take the saved width.
const CHOICE_WIDTH: f32 = 110.0;

/// Inputs above the line, choices the rows change below it.
pub(super) struct Rows<'a> {
    pub(super) ready: bool,
    pub(super) phrase: Option<&'a Arc<Phrase>>,
    pub(super) sounding: [u64; 2],
    pub(super) transport: &'a Transport,
    pub(super) next_sequence: bool,
    pub(super) next_velocity: bool,
    pub(super) controls: &'a Controls,
    /// Sweep is held at 0 for this patch (ADR 0036's pitch-change flag).
    pub(super) sweep_limited: bool,
    /// What the voice sends now: velocity, CC1, macros.
    pub(super) values: (u8, u8, [u8; MACROS]),

    pub(super) selected: SequencePattern,
    pub(super) velocity: SequenceVelocity,
    pub(super) modulation: Option<SequenceModulation>,
    pub(super) macros: [Option<SequenceModulation>; MACROS],
    pub(super) dragging: bool,
    pub(super) dropped: bool,
    pub(super) open_mml: bool,
    pub(super) toggle_playback: bool,
}

/// Wide arrows beside a narrow dropdown are easy to hit.
fn arrow(ui: &mut egui::Ui, forward: bool, hover: &str) -> bool {
    let text = if forward { ">" } else { "<" };
    ui.add(egui::Button::new(text).min_size(egui::vec2(44.0, 0.0)))
        .on_hover_text(hover)
        .clicked()
}

pub(super) fn show(ui: &mut egui::Ui, r: &mut Rows) {
    let ready = r.ready;
    let (velocity_value, modulation_value, macro_values) = r.values;
    ui.group(|ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(t("sequence_label"));
            if (ui.add_enabled(ready, egui::Button::new(t("sequence_chord"))))
                .on_hover_text(t("sequence_chord_tip"))
                .clicked()
            {
                r.open_mml = true;
            }
            ui.add_enabled_ui(ready, |ui| {
                if arrow(ui, false, t("sequence_previous")) {
                    r.selected = r.selected.adjacent(false);
                }
                egui::ComboBox::from_id_salt("sequence_type")
                    .selected_text(r.selected.label())
                    .width(CHOICE_WIDTH)
                    .show_ui(ui, |ui| {
                        for &pattern in SequencePattern::TYPES {
                            ui.selectable_value(&mut r.selected, pattern, pattern.label());
                        }
                        if r.phrase.is_some() {
                            let custom = SequencePattern::Custom;
                            ui.selectable_value(&mut r.selected, custom, custom.label());
                        }
                    });
                if arrow(ui, true, t("sequence_next")) || r.next_sequence {
                    r.selected = r.selected.adjacent(true);
                }
            });
            r.toggle_playback = r.transport.button(ui);
            keyboard::show(ui, r.selected, r.phrase, r.sounding);
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(t("sequence_velocity"));
            ui.add_enabled_ui(ready, |ui| {
                if arrow(ui, false, t("sequence_velocity_previous")) {
                    r.velocity = r.velocity.adjacent(false);
                }
                egui::ComboBox::from_id_salt("sequence_velocity")
                    .selected_text(r.velocity.label())
                    .width(CHOICE_WIDTH)
                    .show_ui(ui, |ui| {
                        for &choice in SequenceVelocity::TYPES {
                            ui.selectable_value(&mut r.velocity, choice, choice.label());
                        }
                    })
                    .response
                    .on_hover_text(t("sequence_velocity_tip"));
                if arrow(ui, true, t("sequence_velocity_next")) || r.next_velocity {
                    r.velocity = r.velocity.adjacent(true);
                }
            });
            value_bar(ui, velocity_value, egui::Sense::hover());
        });
        // "-" sends nothing: show the plugin's own value when its state reports it.
        let shown = |choice: Option<SequenceModulation>, own: Option<u8>, sent| {
            choice.map_or(own, |_| None).unwrap_or(sent)
        };
        let controls = r.controls;
        ui.horizontal_wrapped(|ui| {
            ui.label(t("sequence_cc1"));
            ui.add_enabled_ui(ready, |ui| {
                modulation_selector(
                    ui,
                    "sequence_modulation",
                    &mut r.modulation,
                    r.sweep_limited,
                    t("sequence_cc1_tip"),
                )
            });
            let value = if r.sweep_limited && r.modulation == Some(SequenceModulation::Sweep) {
                0
            } else {
                shown(r.modulation, controls.wheel, modulation_value)
            };
            let drag = ui.add_enabled_ui(ready, |ui| drag_bar(ui, value)).inner;
            drag.apply(&mut r.modulation, &mut r.dragging, &mut r.dropped);
        });
        for (index, target) in controls.targets.iter().enumerate() {
            let Some(target) = target else { continue };
            ui.horizontal_wrapped(|ui| {
                let (number, sent) = match target {
                    MacroTarget::Cc(cc) => (
                        format!("CC{cc} {}", controls.labels[index]),
                        t("sequence_macro_cc"),
                    ),
                    MacroTarget::Parameter => (
                        controls.labels[index].to_string(),
                        t("sequence_macro_parameter"),
                    ),
                };
                match &controls.names[index] {
                    Some(name) => ui.label(name).on_hover_text(number),
                    None => ui.label(number),
                };
                ui.add_enabled_ui(ready, |ui| {
                    let seconds = MACRO_HALF_PERIOD_MS[index] as f64 / 1000.0;
                    let seconds = format!("{seconds:.1}");
                    let hover = render(
                        "sequence_macro_tip",
                        &[("sent", sent), ("seconds", &seconds)],
                    );
                    modulation_selector(
                        ui,
                        ("sequence_macro_modulation", index),
                        &mut r.macros[index],
                        false,
                        &hover,
                    )
                });
                let own = controls.macros[index];
                let value = shown(r.macros[index], own, macro_values[index]);
                let drag = ui.add_enabled_ui(ready, |ui| drag_bar(ui, value)).inner;
                drag.apply(&mut r.macros[index], &mut r.dragging, &mut r.dropped);
            });
        }
    });
}

/// A patch change sets fixed values back to "-" (ADR 0036).
fn modulation_selector(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    choice: &mut Option<SequenceModulation>,
    sweep_limited: bool,
    hover: &str,
) {
    if arrow(ui, false, t("sequence_modulation_previous")) {
        *choice = SequenceModulation::adjacent(*choice, false);
    }
    egui::ComboBox::from_id_salt(id)
        .selected_text(
            if sweep_limited && *choice == Some(SequenceModulation::Sweep) {
                "sweep-0".into()
            } else {
                SequenceModulation::label(*choice)
            },
        )
        .width(CHOICE_WIDTH)
        .show_ui(ui, |ui| {
            for value in SequenceModulation::CHOICES {
                ui.selectable_value(choice, value, SequenceModulation::label(value));
            }
        })
        .response
        .on_hover_text(hover);
    if arrow(ui, true, t("sequence_modulation_next")) {
        *choice = SequenceModulation::adjacent(*choice, true);
    }
}

#[cfg(test)]
mod tests;

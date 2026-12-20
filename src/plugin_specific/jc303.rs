//! JC303's macro rows, and the shared check of its sequencer sync (ADR 0044).
use super::Controls;
use crate::{
    ffi::parameters::Parameter,
    sequence_modulation::{MACROS, MacroTarget},
};

pub(crate) use crate::chain::playable_state::{internal_sync, supports};

pub(crate) const PARAMETER_ROWS: [(&str, &str); MACROS] = [
    ("Cutoff", "Cutoff"),
    ("Resonance", "Resonance"),
    ("EnvMod", "Filt. EnvMod"),
    ("Decay", "Filt. Decay"),
    ("Accent", "Accent"),
    ("Waveform", "Waveform"),
    ("Drive", "OD Drive"),
    ("Dry/Wet", "OD Dry/Wet"),
];

pub(crate) fn controls(parameters: &[Parameter]) -> Controls {
    let mut controls = Controls::default();
    for (index, (name, label)) in PARAMETER_ROWS.into_iter().enumerate() {
        if let Some(p) = parameters.iter().find(|p| p.eligible && p.name == name) {
            controls.targets[index] = Some(MacroTarget::Parameter);
            controls.labels[index] = label;
            controls.macros[index] = p
                .checked_current()
                .and_then(|value| p.domain()?.position(value))
                .ok()
                .map(|position| (position.get() * 127.0).round() as u8);
        }
    }
    controls
}

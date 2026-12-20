//! ADR 0038: the MIDI CCs that move Control A / B of TyrellN6 and Zebralette3, only when
//! the patch uses them.
use super::Controls;
use crate::config::PluginKey;
use crate::sequence_modulation::MacroTarget;
use cmrt_core::H2pPatch;

#[cfg(test)]
#[path = "u_he_control_tests.rs"]
mod tests;

const LABELS: [&str; 2] = ["Control A", "Control B"];

fn product(plugin: &PluginKey) -> Option<&'static str> {
    (plugin.format == "CLAP")
        .then(|| cmrt_core::h2p_product_of(&plugin.id))
        .flatten()
}

pub(super) fn supports(plugin: &PluginKey) -> bool {
    product(plugin).is_some()
}

pub(super) fn controls(plugin: &PluginKey, state: &[u8]) -> Controls {
    let mut controls = Controls::default();
    let Some(patch) = product(plugin).and_then(|product| H2pPatch::parse(product, state).ok())
    else {
        return controls;
    };
    for (i, control) in patch.controls().into_iter().enumerate() {
        controls.targets[i] = control.cc.filter(|_| control.used).map(MacroTarget::Cc);
        controls.labels[i] = LABELS[i];
        controls.names[i] = control.name;
    }
    controls
}

//! Altitude: exclude the macro values from the favorite comparison.
use crate::config::PluginKey;
use crate::instrument_macros::altitude;
use cmrt_core::AltitudeState;

#[cfg(test)]
#[path = "altitude_tests.rs"]
pub(crate) mod tests;

/// A state `AltitudeState` cannot read may keep something else at the macro offsets.
pub(super) fn same_sound(plugin: &PluginKey, left: &[u8], right: &[u8]) -> bool {
    if plugin.format != "CLAP" || plugin.id != altitude::ID || left.len() != right.len() {
        return false;
    }
    let ignored = AltitudeState::MACRO_VALUES;
    left.iter()
        .zip(right)
        .enumerate()
        .all(|(i, (a, b))| a == b || ignored.contains(&i))
        && [left, right]
            .iter()
            .all(|state| AltitudeState::parse(state).is_ok())
}

//! Altitude's macros 1-4; cmrt-core decodes the state and checks its shape.
use super::Macro;
use cmrt_core::AltitudeState;
#[cfg(test)]
#[path = "altitude_tests.rs"]
pub(crate) mod tests;

pub const ID: &str = "nakst.Altitude";

/// The state holds no version, so only a state of another shape is refused.
/// CC1 onto a macro is modulation on top of its parameter, not a second writer, so `ccs`
/// stays empty.
pub(super) fn routed(state: &[u8]) -> Option<Vec<Macro>> {
    let macros = AltitudeState::parse(state).ok()?.macros();
    Some(
        macros
            .into_iter()
            .enumerate()
            .filter(|(_, m)| !m.destinations.is_empty())
            .map(|(i, m)| {
                let name = m.name.trim();
                Macro {
                    number: i + 1,
                    position: Some(m.value.into()),
                    bipolar: false,
                    name: (!name.is_empty() && name != format!("Macro {}", i + 1))
                        .then(|| name.to_owned()),
                    ccs: Vec::new(),
                }
            })
            .collect(),
    )
}

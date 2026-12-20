use super::*;
use crate::{patch_catalog::Candidate, plugin_specific::same_favorite_state};

fn plugin() -> PluginKey {
    PluginKey {
        format: "CLAP".into(),
        id: altitude::ID.into(),
        name: "Altitude".into(),
        vendor: "nakst".into(),
        bundle_path: "X:/plugins/Altitude.clap".into(),
    }
}

/// The installed catalog's factory patch `name`.
pub(crate) fn candidate(name: &str) -> Candidate {
    let suffix = format!("/{name}.synthpatch:a");
    crate::patch_catalog::load()
        .unwrap()
        .into_iter()
        .find(|c| c.plugin_id == altitude::ID && c.display.ends_with(&suffix))
        .unwrap_or_else(|| panic!("{name} is not in the catalog"))
}

pub(crate) fn installed(candidate: &Candidate) -> PluginKey {
    PluginKey {
        bundle_path: candidate.bundle_path.to_string_lossy().into_owned(),
        ..plugin()
    }
}

/// The name, plugin and state of the factory patch `name`, prepared as the browser does.
pub(crate) fn factory(name: &str) -> (String, PluginKey, Vec<u8>) {
    let patch = candidate(name);
    let state =
        crate::state_request::catalog(&patch.plugin_id, &patch.bundle_path, &patch.path).unwrap();
    (name.into(), installed(&patch), state)
}

fn state(values: [f32; 4], name: &str, cutoff: f32) -> Vec<u8> {
    let [a, b, c, d] = values;
    altitude::tests::state(
        [
            (name, a, true),
            ("HP", b, true),
            ("Macro 3", c, false),
            ("Macro 4", d, false),
        ],
        cutoff,
    )
}

#[test]
fn only_the_macro_values_are_excluded() {
    let a = state([0.0, 0.0, 0.5, 0.5], "Phaser", 0.4);
    let moved = state([1.0, 0.3, 0.2, 0.9], "Phaser", 0.4);
    assert!(same_favorite_state(&plugin(), &a, &moved));
    for other in [
        state([0.0, 0.0, 0.5, 0.5], "Phaser", 0.41),
        state([0.0, 0.0, 0.5, 0.5], "Phasor", 0.4),
        state([f32::NAN, 0.0, 0.5, 0.5], "Phaser", 0.4),
        state([0.0, 1.1, 0.5, 0.5], "Phaser", 0.4),
        state([0.0, 0.0, 0.5, -0.1], "Phaser", 0.4),
    ] {
        assert!(!same_favorite_state(&plugin(), &a, &other));
    }
    let around = [
        AltitudeState::MACRO_VALUES.start - 1,
        AltitudeState::MACRO_VALUES.end,
        moved.len() - 1,
    ];
    for offset in around {
        let mut other = moved.clone();
        other[offset] ^= 1;
        assert!(!same_sound(&plugin(), &a, &other), "{offset}");
    }
    let mut longer = moved.clone();
    longer.extend([0; 12]);
    assert!(!same_sound(&plugin(), &a, &longer));
    for (format, id) in [("VST3", altitude::ID), ("CLAP", "nakst.Apricot")] {
        let mut other = plugin();
        other.format = format.into();
        other.id = id.into();
        assert!(!same_sound(&other, &a, &moved));
    }
}

#[test]
fn a_state_of_another_shape_is_compared_byte_for_byte() {
    let mut a = state([0.0, 0.0, 0.5, 0.5], "Phaser", 0.4);
    let mut moved = state([1.0, 0.0, 0.5, 0.5], "Phaser", 0.4);
    for state in [&mut a, &mut moved] {
        state[0] ^= 1;
    }
    assert!(same_favorite_state(&plugin(), &a, &a));
    assert!(!same_favorite_state(&plugin(), &a, &moved));
}

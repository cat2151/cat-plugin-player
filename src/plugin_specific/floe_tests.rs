use super::*;
use crate::{
    favorites_store::{FavoriteCapture, Library},
    sequence_pattern::SequencePattern,
};

fn plugin() -> PluginKey {
    PluginKey {
        format: "CLAP".into(),
        id: "com.floe-audio.floe".into(),
        name: "Floe".into(),
        vendor: String::new(),
        bundle_path: "X:/plugins/Floe.clap".into(),
    }
}

/// `macros` are the values of parameters 101-104; parameter 0 is the volume.
fn fixture(macros: [f32; 4], volume: f32, dirty: u8, mapping: u32) -> Vec<u8> {
    let mut b = Vec::new();
    b.extend_from_slice(&0x2a491f93u32.to_le_bytes());
    b.extend_from_slice(&30u16.to_le_bytes());
    b.extend_from_slice(&0x00020002u32.to_le_bytes());
    for _ in 0..3 {
        b.extend_from_slice(&[0, 0]); // No instrument, no velocity-curve points.
        b.extend_from_slice(&[0; 16 + 64 * 8 + 2]);
    }
    b.push(0); // Tags.
    b.extend_from_slice(&[0; 6]); // Author, description, instance ID strings.
    b.extend_from_slice(&5u16.to_le_bytes());
    let values = [(0u32, volume)].into_iter().chain((101..).zip(macros));
    for (id, value) in values {
        b.extend_from_slice(&id.to_le_bytes());
        b.extend_from_slice(&value.to_le_bytes());
    }
    b.push(4);
    b.extend_from_slice(&[0; 20]); // Four empty macro names/destinations.
    b.push(0); // No IR.
    b.extend_from_slice(&[0; 8]); // Integrity check, FX order/visibility counts.
    b.extend_from_slice(&1u32.to_le_bytes());
    b.push(1);
    b.extend_from_slice(&mapping.to_le_bytes());
    b.extend_from_slice(&[0; 20]); // Config, display name/category, UUID.
    b.push(dirty);
    b
}

const MACROS: [f32; 4] = [1.0, 0.0, 0.5, 0.25];

#[test]
fn only_macro_values_and_dirty_flag_are_excluded() {
    let a = fixture(MACROS, 0.8, 0, 101);
    let b = fixture([0.4, 1.0, 0.0, 0.75], 0.8, 1, 101);
    assert!(same_sound(&plugin(), &a, &b));
    assert!(crate::plugin_specific::same_favorite_state(
        &plugin(),
        &a,
        &b
    ));
    // The CC mapping does not decide which macro values are excluded.
    for mapping in [0, 102] {
        assert!(same_sound(
            &plugin(),
            &fixture(MACROS, 0.8, 0, mapping),
            &fixture([0.4; 4], 0.8, 1, mapping)
        ));
    }
    for state in [
        fixture(MACROS, 0.7, 0, 101),
        fixture(MACROS, 0.8, 0, 102),
        fixture([1.0, 0.0, 0.5, f32::NAN], 0.8, 1, 101),
        fixture([1.0, 0.0, 1.1, 0.25], 0.8, 1, 101),
        fixture([1.0, -0.1, 0.5, 0.25], 0.8, 1, 101),
        fixture(MACROS, 0.8, 2, 101),
    ] {
        assert!(!same_sound(&plugin(), &a, &state));
    }
    for offset in [0, 4, 6] {
        let mut other = b.clone();
        other[offset] ^= 1;
        assert!(!same_sound(&plugin(), &a, &other));
    }
    let mut trailing = b.clone();
    trailing.push(0);
    assert!(!same_sound(&plugin(), &a, &trailing));
    assert!(!same_sound(&plugin(), &a, &b[..b.len() - 1]));
    let mut other = plugin();
    other.format = "VST3".into();
    assert!(!same_sound(&other, &a, &b));
    other = plugin();
    other.id = "other".into();
    assert!(!same_sound(&other, &a, &b));
}

#[test]
fn macro_values_deduplicate_without_changing_state_name_or_pattern_identity() {
    let directory = std::env::temp_dir().join(format!(
        "cat-floe-macros-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let config = directory.join("config.toml");
    let original = fixture(MACROS, 0.8, 0, 101);
    let played = fixture([0.4, 0.3, 0.2, 0.1], 0.8, 1, 101);
    let mut library = Library::default();
    let first = library
        .add(&config, plugin(), false, &original, SequencePattern::Steps)
        .unwrap();
    library.rename(&config, &first.id, "My harp").unwrap();
    let capture = FavoriteCapture {
        preset_name: None,
        sequence_pattern: SequencePattern::Steps,
        selected_sequence: None,
        mml: None,
    };
    let same = library
        .add_automatic(&config, plugin(), false, &played, capture.clone())
        .unwrap();
    assert_eq!(same.id, first.id);
    assert_eq!(same.name, "My harp");
    assert_eq!(library.state(&config, &first.id).unwrap(), original);
    let other = library
        .add_automatic(
            &config,
            plugin(),
            false,
            &played,
            FavoriteCapture {
                preset_name: None,
                sequence_pattern: SequencePattern::GuitarArpeggio,
                ..capture.clone()
            },
        )
        .unwrap();
    assert_ne!(other.id, first.id);
    let manual = library
        .add(
            &config,
            plugin(),
            false,
            &fixture(MACROS, 0.7, 1, 101),
            SequencePattern::Steps,
        )
        .unwrap();
    assert_ne!(manual.id, first.id);
    assert_eq!(library.entries.len(), 3);
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
#[ignore = "requires saved Floe CLAP snapshots; reads user files only"]
fn saved_floe_snapshots_keep_two_patterns() {
    let config = crate::config::path().unwrap();
    let library: Library = toml::from_str(
        &std::fs::read_to_string(config.parent().unwrap().join("favorites/index.toml")).unwrap(),
    )
    .unwrap();
    let entries: Vec<_> = library
        .entries
        .iter()
        .filter(|e| e.plugin.id == plugin().id && !e.name.contains("Taiko"))
        .collect();
    assert!(!entries.is_empty());
    let first = library.state(&config, &entries[0].id).unwrap();
    let directory = std::env::temp_dir().join(format!(
        "cat-saved-floe-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let temporary_config = directory.join("config.toml");
    let mut deduplicated = Library::default();
    let mut patterns = std::collections::BTreeSet::new();
    for entry in entries {
        let state = library.state(&config, &entry.id).unwrap();
        assert!(same_sound(&entry.plugin, &first, &state));
        patterns.insert(entry.sequence_pattern as u8);
        deduplicated
            .add_automatic(
                &temporary_config,
                entry.plugin.clone(),
                false,
                &state,
                FavoriteCapture {
                    preset_name: None,
                    sequence_pattern: entry.sequence_pattern,
                    selected_sequence: None,
                    mml: None,
                },
            )
            .unwrap();
    }
    assert_eq!(deduplicated.entries.len(), patterns.len());
    assert_eq!(
        patterns.len(),
        2,
        "the two saved performance patterns must stay separate"
    );
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn startup_delay_uses_exact_clap_id_not_display_metadata() {
    let mut key = plugin();
    key.name = "Renamed".into();
    assert_eq!(
        crate::plugin_specific::automatic_note_start_delay(&key).as_millis(),
        100
    );
    key.format = "VST3".into();
    assert!(crate::plugin_specific::automatic_note_start_delay(&key).is_zero());
    key.format = "CLAP".into();
    key.id = "other".into();
    key.name = "Floe".into();
    assert!(crate::plugin_specific::automatic_note_start_delay(&key).is_zero());
}

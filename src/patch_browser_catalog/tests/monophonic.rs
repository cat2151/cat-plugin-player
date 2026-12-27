use super::*;
use cmrt_patches::{PatchRole, monophonic::MONOPHONIC};

fn mono(id: &str, name: &str, display: &str, category: Option<&str>) -> Candidate {
    let mut patch = candidate(id, name, display, category);
    patch.entry = patch.entry.with_known_mono(category.map(str::to_owned));
    patch
}

/// (`plugin_id`, `display`) of the patches listed under a role's preset.
fn listed(snapshot: &Snapshot, role: PatchRole, preset: &str) -> Vec<(String, String)> {
    let role = FilterGroup::ALL
        .iter()
        .position(|group| group.role() == Some(role))
        .unwrap();
    let preset = snapshot.presets[role]
        .iter()
        .position(|p| p.label == preset)
        .unwrap();
    let mut listed: Vec<_> = snapshot
        .filter(role, preset, "")
        .unwrap()
        .iter()
        .map(|&index| &snapshot.candidates[index])
        .map(|c| (c.plugin_id.clone(), c.display.clone()))
        .collect();
    listed.sort();
    listed
}

fn key(plugin_id: &str, display: &str) -> (String, String) {
    (plugin_id.into(), display.into())
}

#[test]
fn chord_patches_known_to_be_mono_are_listed_under_lead_per_plugin() {
    let snapshot = Snapshot::build(
        vec![
            mono("obxf", "OB-Xf", "Solo Brass", Some("Brass")),
            candidate("obxf", "OB-Xf", "Brassy", Some("Brass")),
            candidate("other", "Other", "Solo Brass", Some("Brass")),
            mono("obxf", "OB-Xf", "Sub", Some("Bass")),
        ],
        &[],
    )
    .unwrap();
    let solo = [key("obxf", "Solo Brass")];
    assert_eq!(listed(&snapshot, PatchRole::Lead, "ALL"), solo);
    assert_eq!(listed(&snapshot, PatchRole::Lead, MONOPHONIC), solo);
    assert_eq!(
        listed(&snapshot, PatchRole::Chord, "ALL"),
        [key("obxf", "Brassy"), key("other", "Solo Brass")]
    );
    assert_eq!(
        listed(&snapshot, PatchRole::Bass, "ALL"),
        [key("obxf", "Sub")]
    );
}

#[test]
fn saved_conditions_decide_which_mono_patches_are_chord_each_time() {
    let users = |role: &str, pattern: &str| {
        cmrt_patch_select::prepare_user_presets(vec![(role.into(), pattern.into())])
    };
    let build = |candidates, users: &[_]| Snapshot::build(candidates, users).unwrap();
    let plain = build(
        vec![
            mono("a", "Alpha", "Zebra", None),
            candidate("a", "Alpha", "Zebra Wide", None),
            mono("a", "Alpha", "Solo Brass", Some("Brass")),
        ],
        &[],
    );
    let brass = [key("a", "Solo Brass")];
    assert_eq!(listed(&plain, PatchRole::Lead, "ALL"), brass);

    // Saving a condition rebuilds from the candidates already marked.
    let chord = build(plain.candidates.clone(), &users("chord", "zebra"));
    assert_eq!(
        listed(&chord, PatchRole::Lead, MONOPHONIC),
        [key("a", "Solo Brass"), key("a", "Zebra")]
    );
    assert_eq!(
        listed(&chord, PatchRole::Chord, "ALL"),
        [key("a", "Zebra Wide")]
    );

    let bass = build(chord.candidates.clone(), &users("bass", "brass"));
    assert_eq!(listed(&bass, PatchRole::Bass, "ALL"), brass);
    assert!(listed(&bass, PatchRole::Lead, "ALL").is_empty());

    let deleted = build(bass.candidates.clone(), &[]);
    assert_eq!(listed(&deleted, PatchRole::Lead, "ALL"), brass);
    assert_eq!(
        listed(&deleted, PatchRole::Etc, "ALL"),
        listed(&plain, PatchRole::Etc, "ALL")
    );
}

#[test]
#[ignore = "requires the installed cmrt catalog and its Surge XT voicing table; no audio/UI"]
fn installed_chord_role_lists_no_patch_known_to_be_mono() {
    let (catalog, _) = cmrt_tui_core::patch_catalog_cache::load()
        .unwrap()
        .into_parts();
    let known: std::collections::BTreeSet<_> = catalog
        .known_mono()
        .keys()
        .filter_map(|&index| {
            let reference = &catalog.audio_patches()[index].reference;
            let plugin = catalog
                .patch_plugins()
                .audio_info_for_ref(reference)
                .unwrap();
            Some(key(plugin.plugin_id.as_deref()?, &reference.display))
        })
        .collect();
    let candidates = crate::patch_catalog::load().unwrap();
    let started = std::time::Instant::now();
    let snapshot = Snapshot::build(candidates.clone(), &[]).unwrap();
    println!("build: {:?}", started.elapsed());
    let mono_chords = |snapshot: &Snapshot| {
        listed(snapshot, PatchRole::Chord, "ALL")
            .into_iter()
            .filter(|patch| known.contains(patch))
            .count()
    };
    let moved = listed(&snapshot, PatchRole::Lead, MONOPHONIC);
    println!("{} known mono, {} moved", known.len(), moved.len());
    assert_eq!(mono_chords(&snapshot), 0);
    assert!(moved.iter().all(|patch| known.contains(patch)));
    assert!(moved.iter().any(|(_, d)| d.contains("Bright Mono Brass")));
    assert!(moved.iter().any(|(_, d)| d.contains("Solo Violin")));

    let users = cmrt_patch_select::prepare_user_presets(vec![("chord".into(), "lead".into())]);
    let with_condition = Snapshot::build(candidates, &users).unwrap();
    println!(
        "{} moved with a chord condition",
        listed(&with_condition, PatchRole::Lead, MONOPHONIC).len()
    );
    assert_eq!(mono_chords(&with_condition), 0);
}

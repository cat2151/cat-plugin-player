//! Every patch and effect preset the browsers offer, through the SMF form and back.
use super::*;
use crate::{
    patch_reference::{PatchReference, Source},
    patch_roots::{portable, resolve},
};

/// The instruments whose factory patches lie inside the plugin binary.
const BUILT_IN: [&str; 3] = ["nakst.Altitude", "nakst.Apricot", "com.hyperfocusdsp.niner"];

#[test]
#[ignore = "requires cmrt's patch catalog and the installed plugins; opens no plugin"]
fn every_offered_source_survives_the_smf_form() {
    let mut roots = crate::patch_roots_request::table().unwrap();
    let mut offered: Vec<(bool, PatchReference)> = Vec::new();
    for candidate in crate::patch_catalog::load().unwrap() {
        let Some(plugin) = (roots.plugins.iter()).find(|p| p.id == candidate.plugin_id) else {
            continue;
        };
        let built_in = candidate.path.starts_with(&candidate.bundle_path);
        offered.push((
            built_in,
            PatchReference {
                plugin: PluginKey {
                    format: candidate.format.clone(),
                    id: candidate.plugin_id.clone(),
                    name: candidate.plugin_name.clone(),
                    vendor: String::new(),
                    bundle_path: plugin.bundle_path.clone(),
                },
                source: source(&candidate).unwrap(),
                display: candidate.display.clone(),
            },
        ));
    }
    let effects = cmrt_core::AudioEffectCatalog::discover();
    for preset in effects.presets() {
        let effect = crate::effect_catalog::Candidate::new(&effects, preset).unwrap();
        let Some(plugin) = (roots.plugins.iter()).find(|p| p.id == effect.plugin_id) else {
            continue;
        };
        offered.push((
            false,
            PatchReference {
                plugin: PluginKey {
                    format: plugin.format.clone(),
                    id: plugin.id.clone(),
                    name: effect.plugin_name.clone(),
                    vendor: String::new(),
                    bundle_path: plugin.bundle_path.clone(),
                },
                source: Source::Effect {
                    path: effect.preset.path.clone(),
                    value: effect.preset.value.clone(),
                },
                display: effect.preset.display.clone(),
            },
        ));
    }
    let mut counts = std::collections::BTreeMap::<String, (usize, usize)>::new();
    let mut lost = Vec::new();
    for (built_in, reference) in &offered {
        let count = counts.entry(reference.plugin.id.clone()).or_default();
        count.0 += 1;
        let saved = portable(reference, &mut roots);
        let json = serde_json::to_string(&saved).unwrap();
        let back = saved.and_then(|s| resolve(&s, &mut roots));
        if back.as_ref() == Ok(reference) {
            count.1 += 1;
        } else {
            lost.push(format!("{}: {back:?}", reference.display));
        }
        if *built_in {
            assert!(
                !json.contains('\\') && !json.contains(":/") && !json.contains("Users"),
                "{json}"
            );
        }
    }
    for (id, (all, same)) in &counts {
        println!("{id}: {same} of {all} came back the same");
    }
    assert!(lost.is_empty(), "{lost:#?}");
    for id in BUILT_IN {
        let count = (offered.iter())
            .filter(|(built_in, r)| *built_in && r.plugin.id == id)
            .count();
        println!("{id}: {count} built-in patches");
        assert!(count > 0, "{id} has no built-in patch");
    }
}

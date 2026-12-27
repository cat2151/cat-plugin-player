use super::*;
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};
use std::time::{Duration, Instant};

fn candidate() -> Candidate {
    Candidate {
        format: "CLAP".into(),
        plugin_id: SURGE_ID.into(),
        plugin_name: "Surge XT".into(),
        display: "Bass/One.fxp".into(),
        path: "X:/patches/Bass/One.fxp".into(),
        bundle_path: "X:/plugins/Surge.clap".into(),
        entry: cmrt_patch_select::PatchCatalogEntry::from_display("Bass/One.fxp".into()),
        measurement: Default::default(),
    }
}

fn plugin(format: &str, id: &str) -> PluginInfo {
    PluginInfo {
        index: 27,
        name: "Surge XT".into(),
        vendor: String::new(),
        format: format.into(),
        id: id.into(),
        bundle_path: String::new(),
        kind: crate::plugin_list::PluginKind::Instrument,
    }
}

fn poll(catalog: &mut Catalog) -> crate::status_line::StatusLine {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if let Some(message) = catalog.update_with(false, || panic!("second load"), || {}) {
            return message;
        }
        assert!(Instant::now() < deadline);
        std::thread::yield_now();
    }
}

#[test]
fn callback_gate_nonblocking_completion_repaint_and_one_shot() {
    let mut catalog = Catalog::default();
    catalog.update_with(false, || panic!("before callback"), || {});
    assert!(matches!(catalog.state, State::NotStarted));
    let (release, wait) = mpsc::channel();
    let (repainted, repaint) = mpsc::channel();
    let count = Arc::new(AtomicUsize::new(0));
    let worker_count = count.clone();
    assert!(
        catalog
            .update_with(
                true,
                move || {
                    worker_count.fetch_add(1, Ordering::SeqCst);
                    wait.recv().unwrap();
                    Ok(vec![candidate()])
                },
                move || {
                    repainted.send(()).unwrap();
                }
            )
            .is_none()
    );
    // The loader remains blocked; a later GUI frame can still return immediately.
    assert!(
        catalog
            .update_with(true, || panic!("second load"), || {})
            .is_none()
    );
    assert!(catalog.eligible.is_empty());
    release.send(()).unwrap();
    repaint.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(poll(&mut catalog).is_empty());
    catalog.update_with(false, || panic!("after stop"), || {});
    catalog.update_with(true, || panic!("after replacement"), || {});
    assert_eq!(count.load(Ordering::SeqCst), 1);
}

#[test]
fn scan_and_read_orders_use_format_and_id_and_reconcile_rescan() {
    for scan_first in [true, false] {
        let mut catalog = Catalog::default();
        let installed = [plugin("CLAP", SURGE_ID)];
        if scan_first {
            catalog.reconcile(&installed);
        }
        catalog.update_with(true, || Ok(vec![candidate()]), || {});
        poll(&mut catalog);
        catalog.reconcile(&installed);
        assert_eq!(catalog.eligible, [0]);
        for wrong in [plugin("VST3", SURGE_ID), plugin("CLAP", "other-id")] {
            catalog.reconcile(&[wrong]);
            assert!(catalog.eligible.is_empty());
        }
        catalog.reconcile(&installed);
        assert_eq!(catalog.eligible, [0]);
        catalog.reconcile(&[]);
        assert!(catalog.eligible.is_empty());
    }
}

#[test]
fn unavailable_empty_and_missing_target_stay_hidden_without_retry() {
    for error in ["missing", "invalid JSON", "unsupported version"] {
        let mut catalog = Catalog::default();
        catalog.update_with(true, move || Err(error.into()), || {});
        assert!(poll(&mut catalog).contains(error));
        catalog.reconcile(&[plugin("CLAP", SURGE_ID)]);
        assert!(catalog.eligible.is_empty());
        catalog.update_with(true, || panic!("retry"), || {});
    }
    let mut catalog = Catalog::default();
    catalog.update_with(true, || Ok(Vec::new()), || {});
    poll(&mut catalog);
    catalog.reconcile(&[plugin("CLAP", SURGE_ID)]);
    assert!(catalog.eligible.is_empty());
}

#[test]
fn seven_identities_same_names_programs_and_effect_exclusion() {
    let ids = [
        SURGE_ID,
        "com.digital-suburban.dexed",
        "com.floe-audio.floe",
        "com.Plogue Art et Technologie, Inc.sforzando",
        "org.baconpaul.six-sines",
        "com.u-he.TyrellN6",
        "com.vastdynamics.VAST2",
    ];
    let installed: Vec<_> = ids.iter().map(|id| plugin("CLAP", id)).collect();
    let mut candidates: Vec<_> = ids
        .iter()
        .map(|id| {
            let mut item = candidate();
            item.plugin_id = (*id).into();
            item.display = "Same name".into();
            item
        })
        .collect();
    for program in ["00 Say Again", "01 LAURIE"] {
        let mut item = candidates[1].clone();
        item.display = format!("Dexed_01.syx/{program}");
        item.path = PathBuf::from(format!("X:/cartridges/{}", item.display));
        candidates.push(item);
    }
    let mut catalog = Catalog::from_candidates(candidates, &installed);
    assert_eq!(catalog.candidates().count(), 9);
    let dexed: Vec<_> = catalog
        .candidates()
        .filter(|c| c.plugin_id == ids[1])
        .collect();
    assert_ne!(dexed[1].path, dexed[2].path);
    assert!(dexed[2].path.to_string_lossy().ends_with("01 LAURIE"));
    let mut changed = installed.clone();
    changed[1].kind = crate::plugin_list::PluginKind::Effect;
    changed[2].format = "VST3".into();
    changed.pop();
    catalog.reconcile(&changed);
    assert_eq!(catalog.candidates().count(), 4);
    assert!(
        catalog
            .candidates()
            .all(|c| c.plugin_id != ids[1] && c.plugin_id != ids[2] && c.plugin_id != ids[6])
    );
    catalog.reconcile(&installed);
    assert_eq!(catalog.candidates().count(), 9);
}

#[test]
#[ignore = "read-only installed catalog acceptance"]
fn installed_catalog_extracts_owned_instrument_clap_paths() {
    let candidates = load().unwrap();
    assert!(!candidates.is_empty());
    for candidate in &candidates {
        assert_eq!(candidate.format, "CLAP");
        assert!(cmrt_patches::supports_catalog_clap_plugin(
            &candidate.plugin_id
        ));
        assert!(candidate.path.is_absolute());
        // Dexed paths carry a program suffix, and factory patches built into the
        // plugin (Apricot, Altitude, Niner) are virtual paths under the bundle.
        // Every other catalog patch is a file.
        if candidate.plugin_id != cmrt_core::DEXED_PLUGIN_ID {
            let file = if candidate.path.starts_with(&candidate.bundle_path) {
                &candidate.bundle_path
            } else {
                &candidate.path
            };
            assert!(file.is_file(), "{}", candidate.path.display());
        }
        assert!(!candidate.display.is_empty());
        assert!(!candidate.plugin_name.is_empty());
    }
    let mut counts = std::collections::BTreeMap::new();
    for candidate in candidates {
        *counts.entry(candidate.plugin_name).or_insert(0usize) += 1;
    }
    println!("owned CLAP candidates by instrument: {counts:?}");
}

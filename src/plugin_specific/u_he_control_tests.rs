use super::*;
use crate::sequence_modulation::{MACROS, cc};

fn plugin(product: &str) -> PluginKey {
    PluginKey {
        format: "CLAP".into(),
        id: format!("com.u-he.{product}"),
        name: product.into(),
        vendor: "u-he".into(),
        bundle_path: String::new(),
    }
}

/// A saved-state layout: metadata, `#ms=` names, sections, then the compressed data.
/// Control A drives LFO 1's rate and Control B LFO 2's, which both products have.
fn state(product: &str, sources: [u8; 2], ccs: &str) -> Vec<u8> {
    let [a, b] = sources;
    format!(
        "#pgm=Test.h2p\n/*@Meta\n\nUsage:\n'MW = lo pass\\r\\nCtrl A = octave mix'\n\n*/\n\n\
         #AM={product}\n#ms=none\n#ms=ModWhl\n#ms=PitchW\n#ms=CtrlA\n#ms=CtrlB\n\
         #cm=PCore\n{ccs}#cm=LFO1\nFMS1={a}\n#cm=LFO2\nFMS1={b}\n\n\n\
         // Section for ugly compressed binary Data\n// DON'T TOUCH THIS\n\n$$$$9\n?CtrlA=1\n=1\n\0\0"
    )
    .into_bytes()
}

const CCS: &str = "CtrlA=2\nCtrlB=11\n";

#[test]
fn each_used_control_becomes_a_row_sending_its_cc() {
    for product in ["TyrellN6", "Zebralette3"] {
        let plugin = plugin(product);
        assert!(crate::plugin_specific::reports_controls(&plugin));
        let both = crate::plugin_specific::controls(&plugin, &state(product, [3, 4], CCS));
        let mut expected = [None; MACROS];
        expected[..2].copy_from_slice(&[Some(2), Some(11)]);
        assert_eq!(both.ccs(), expected);
        assert_eq!(&both.labels[..2], ["Control A", "Control B"]);
        assert_eq!(both.names[0].as_deref(), Some("octave mix"));
        assert_eq!(both.names[1], None);
        let only_b = controls(&plugin, &state(product, [1, 4], CCS));
        assert_eq!(only_b.ccs()[..2], [None, Some(11)]);
    }
}

#[test]
fn unassigned_controls_and_other_plugins_are_hidden() {
    let hidden = [None; MACROS];
    for (product, other) in [("TyrellN6", "Zebralette3"), ("Zebralette3", "TyrellN6")] {
        let clap = plugin(product);
        let no_cc = state(product, [3, 4], "");
        assert_eq!(controls(&clap, &no_cc).ccs(), hidden);
        let used = state(product, [3, 4], CCS);
        assert_eq!(controls(&plugin(other), &used), Controls::default());
        let vst3 = PluginKey {
            format: "VST3".into(),
            ..clap
        };
        assert!(!supports(&vst3));
        assert_eq!(controls(&vst3, &used), Controls::default());
    }
    assert!(!supports(&plugin("Diva")));
}

/// The rows follow the sources a patch uses; its author's text only names them.
#[test]
#[ignore = "requires installed TyrellN6 and Zebralette3 factory patches; reads files only"]
fn every_factory_patch_naming_a_control_uses_it() {
    for (product, patches, used) in [("TyrellN6", 669, [33, 7]), ("Zebralette3", 382, [298, 213])] {
        let plugin = plugin(product);
        let files: Vec<_> = crate::patch_catalog::load()
            .unwrap()
            .into_iter()
            .filter(|c| c.plugin_id == plugin.id && c.path.to_string_lossy().contains("Presets"))
            .map(|c| c.path)
            .filter(|path| !path.to_string_lossy().contains("UserPresets"))
            .collect();
        assert_eq!(files.len(), patches, "{product}");
        let mut found = [0; 2];
        let mut named = [0; 2];
        for path in files {
            let file = std::fs::read(&path).unwrap();
            let read = H2pPatch::parse(product, &file).unwrap().controls();
            let text = String::from_utf8_lossy(&file);
            let usage = text
                .split_once("Usage:\n")
                .map_or("", |(_, rest)| rest.lines().next().unwrap());
            let rows = controls(&plugin, &file);
            for (i, letter) in ["A", "B"].into_iter().enumerate() {
                let says = usage.contains(&format!("Ctrl {letter}"));
                assert!(!says || read[i].used, "{letter}: {}", path.display());
                named[i] += usize::from(says);
                found[i] += usize::from(read[i].used);
                if product == "Zebralette3" {
                    let cc = read[i].used.then_some([74, 11][i]);
                    assert_eq!(rows.ccs()[i], cc, "{letter}: {}", path.display());
                }
            }
        }
        println!("{product}: named {named:?}, used {found:?}");
        assert_eq!(found, used, "{product}");
    }
}

fn level(render: &mut crate::ffi::ProcessorRef, events: &[u32]) -> f64 {
    let mut output = [0.0f32; 512];
    render.process(&[0x2080_3000], &mut output, 2);
    for _ in 0..100 {
        render.process(&[], &mut output, 2);
    }
    let mut first = events.to_vec();
    first.push(0x2090_3064);
    render.process(&first, &mut output, 2);
    let mut sum = 0.0;
    for _ in 0..100 {
        render.process(&[], &mut output, 2);
        sum += output.iter().map(|s| f64::from(*s).powi(2)).sum::<f64>();
    }
    (sum / (100.0 * 512.0)).sqrt()
}

/// Rewrites `key=value` lines of one `#cm=` section.
fn edit(state: &str, section: &str, changes: &[(&str, &str)]) -> String {
    let mut current = "";
    let mut out = String::new();
    for line in state.split_inclusive('\n') {
        let bare = line.trim_end_matches('\n');
        if let Some(name) = bare.strip_prefix("#cm=") {
            current = name;
        }
        let replaced = (current == section)
            .then(|| {
                let (key, _) = bare.split_once('=')?;
                let (_, value) = changes.iter().find(|(k, _)| *k == key)?;
                Some(format!("{key}={value}\n"))
            })
            .flatten();
        out.push_str(replaced.as_deref().unwrap_or(line));
        if line.starts_with("// Section for ugly") {
            current = "";
        }
    }
    out
}

/// One control moves the sound only through the CC saved as `[PCore] CtrlA` / `CtrlB`.
/// `route` connects the modulation source with the given number to something audible.
fn follows_saved_ccs(product: &str, ccs: [u8; 2], route: impl Fn(&str, &str) -> String) {
    use super::super::macro_value_native_tests::open;
    let _dll = crate::native_library::load().unwrap();
    // Read only: the scanned bundle path of the installed CLAP.
    let cache = crate::config::path()
        .unwrap()
        .with_file_name("plugin-list-cache.json");
    let entries: Vec<serde_json::Value> =
        serde_json::from_str(&std::fs::read_to_string(cache).unwrap()).unwrap();
    let key: PluginKey = entries
        .into_iter()
        .filter_map(|entry| serde_json::from_value(entry["plugin"].clone()).ok())
        .find(|key: &PluginKey| key.format == "CLAP" && key.id == plugin(product).id)
        .unwrap();
    let (host, id) = open(&key, 48000);
    let initial = String::from_utf8(host.save_state(id).unwrap()).unwrap();
    let quiet: Vec<u32> = [1].iter().chain(&ccs).map(|c| cc(*c, 0)).collect();
    let opened = |c: u8| [quiet.clone(), vec![cc(c, 127)]].concat();
    for (slot, source) in [(0, "3"), (1, "4")] {
        let (moving, still) = (ccs[slot], ccs[1 - slot]);
        let changes = host.parameter_list_changes(id);
        let routed = edit(
            &route(&initial, source),
            "PCore",
            &[
                ("CtrlA", &ccs[0].to_string()),
                ("CtrlB", &ccs[1].to_string()),
            ],
        );
        host.load_state(id, routed.as_bytes()).unwrap();
        // No rescan follows a patch change, unlike Surge XT: the app reads the state itself.
        assert_eq!(host.parameter_list_changes(id), changes);
        let saved = host.save_state(id).unwrap();
        let read = controls(&key, &saved);
        let mut expected = [None; MACROS];
        expected[slot] = Some(moving);
        assert_eq!(read.ccs(), expected);
        let processor = host.create_chain(id, &[], false, 48000, 256).unwrap();
        let mut render = unsafe { processor.audio_ref() };
        let closed = level(&mut render, &quiet);
        let again = level(&mut render, &quiet);
        let open = level(&mut render, &opened(moving));
        let other = level(&mut render, &opened(still));
        eprintln!(
            "{product} slot {slot}: closed {closed:.5} / {again:.5}, CC{moving} {open:.5}, CC{still} {other:.5}"
        );
        assert!(closed > 0.0);
        assert!(open > closed * 1.25, "CC{moving} did not move the sound");
        for control in [again, other] {
            assert!((control / closed - 1.0).abs() < 0.1, "CC{still} or time");
        }
        drop(processor);
        // The control positions stay out of the settings text, which the favorite
        // comparison reads.
        let played = host.save_state(id).unwrap();
        let settings = |state: &[u8]| {
            let text = String::from_utf8_lossy(state);
            text[..text.find("// Section for ugly").unwrap()].to_owned()
        };
        assert_eq!(settings(&saved), settings(&played));
    }
    host.destroy_instance(id);
}

#[test]
#[ignore = "requires installed TyrellN6 CLAP"]
fn native_tyrell_controls_follow_their_saved_ccs() {
    follows_saved_ccs("TyrellN6", [20, 21], |initial, source| {
        let closed = edit(
            initial,
            "Tyrell",
            &[("Cutoff", "0.00"), ("Res", "0.00"), ("KeyFol", "0.00")],
        );
        edit(
            &closed,
            "PCore",
            &[
                ("MMT1", "Tyrell:Cutoff"),
                ("MMS1", source),
                ("MMD1", "100.00"),
                ("MMS2", "0"),
            ],
        )
    });
}

#[test]
#[ignore = "requires installed Zebralette3 CLAP"]
fn native_zebralette_controls_follow_their_saved_ccs() {
    follows_saved_ccs("Zebralette3", [74, 11], |initial, source| {
        let quiet = edit(
            initial,
            "OSC1",
            &[("Vol", "30.00"), ("VolSrc", "0"), ("Voices", "0")],
        );
        edit(
            &quiet,
            "MM1",
            &[
                ("Active", "1"),
                ("Source", source),
                ("Via", "0"),
                ("Dest1", "OSC1:Vol"),
                ("Depth1", "60.00"),
                ("Dest2", "none:assigned"),
            ],
        )
    });
}

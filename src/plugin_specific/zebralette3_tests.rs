use super::super::macro_value_native_tests::{BLOCK, open, wait_one_block};
use super::*;
use crate::{plugin_specific::same_favorite_state, sequence_modulation::cc};

fn plugin() -> PluginKey {
    PluginKey {
        format: "CLAP".into(),
        id: "com.u-he.Zebralette3".into(),
        name: "Zebralette3".into(),
        vendor: "u-he".into(),
        bundle_path: "X:/plugins/Zebralette3.clap".into(),
    }
}

fn letters(bytes: &[u8]) -> String {
    bytes
        .iter()
        .flat_map(|b| [b >> 4, b & 15])
        .map(|half| char::from(b'a' + half))
        .collect()
}

/// Packs `data` with `words` in the given order, each byte run as one unit.
fn packed(words: &[&[u8]], data: &[u8]) -> String {
    let mut units = String::new();
    let mut rest = data;
    while !rest.is_empty() {
        let (unit, letters) = words
            .iter()
            .zip(WORD_LETTERS)
            .find(|(word, _)| rest.starts_with(word))
            .map_or_else(
                || (&rest[..1], letters(&rest[..1])),
                |(word, letter)| (*word, char::from(*letter).to_string()),
            );
        let count = rest
            .chunks(unit.len())
            .take_while(|chunk| *chunk == unit)
            .count();
        units += &letters;
        if count > 1 {
            units += &(count - 1).to_string();
        }
        if units.lines().last().is_some_and(|line| line.len() > 60) {
            units.push('\n');
        }
        rest = &rest[unit.len() * count..];
    }
    let words: Vec<_> = words.iter().map(|word| letters(word)).collect();
    format!("{}\n?{}!{units}=12345\n\0\0", data.len(), words.join(":"))
}

fn data(clock: u32, curve: u8) -> Vec<u8> {
    let mut data = vec![0; CLOCK_CHUNK];
    data[7..10].copy_from_slice(&[1, 1, 0x1a]);
    data.extend(CLOCK_HEADER);
    data.extend(clock.to_le_bytes());
    data.extend([0, 0, 0x80, 0x3f].repeat(30));
    data.extend([curve, 0x2a]);
    data
}

const WORDS: [&[u8]; 3] = [&[0, 0, 0x80, 0x3f], &[0], b"cbMA"];

fn state_of(volume: u32, packed: &str) -> Vec<u8> {
    format!(
        "#pgm=Test.h2p\n#AM=Zebralette3\n#Vers=1\n#Endian=little\n#cm=PCore\nRev=20399\n\
         #cm=OSC1\nVol={volume}.00\n\n\n\n{COMPRESSED}{packed}"
    )
    .into_bytes()
}

fn state(volume: u32, clock: u32, curve: u8) -> Vec<u8> {
    state_of(volume, &packed(&WORDS, &data(clock, curve)))
}

#[test]
fn only_the_clock_is_excluded() {
    let first = state(24, 0x0001_a3c9, 7);
    // The word list may be ordered differently for the same data.
    let reordered = [WORDS[1], WORDS[2], WORDS[0]];
    for played in [
        state(24, 0x0002_1449, 7),
        state_of(24, &packed(&reordered, &data(9, 7))),
    ] {
        assert!(same_favorite_state(&plugin(), &first, &played));
        assert!(same_favorite_state(&plugin(), &played, &first));
    }
    for other in [state(23, 0x0001_a3c9, 7), state(24, 0x0001_a3c9, 8)] {
        assert!(!same_favorite_state(&plugin(), &first, &other));
    }
    let text = String::from_utf8(state(24, 1, 7)).unwrap();
    let renamed = text.replace("Test.h2p", "Other.h2p");
    assert!(!same_favorite_state(&plugin(), &first, renamed.as_bytes()));
}

#[test]
fn unknown_plugins_builds_and_data_use_exact_bytes() {
    let [first, played] = [1, 2].map(|clock| String::from_utf8(state(24, clock, 7)).unwrap());
    for (format, id) in [("VST3", plugin().id), ("CLAP", "com.u-he.TyrellN6".into())] {
        let other = PluginKey {
            format: format.into(),
            id,
            ..plugin()
        };
        assert!(!same_favorite_state(
            &other,
            first.as_bytes(),
            played.as_bytes()
        ));
    }
    let length = data(1, 7).len();
    for (from, to) in [
        ("Rev=20399", "Rev=20400".to_owned()),
        ("#Vers=1\n", "#Vers=2\n".into()),
        ("#AM=Zebralette3", "#AM=TyrellN6".into()),
        ("\n\0\0", String::new()),
        ("=12345", String::new()),
        ("!", String::new()),
        // A length that does not match, an undefined word and an endless repeat.
        (&format!("$$$${length}"), format!("$$$${}", length + 1)),
        ("=12345", "Z=12345".into()),
        ("=12345", "r99999999999999999999=12345".into()),
        ("=12345", "r999999999=12345".into()),
        // The clock chunk no longer starts with its tag.
        (&letters(b"cbMA"), letters(b"cbMB")),
    ] {
        let [a, b] = [&first, &played].map(|state| {
            assert!(state.contains(from), "{from}");
            state.replace(from, &to)
        });
        assert!(
            !same_favorite_state(&plugin(), a.as_bytes(), b.as_bytes()),
            "{from:?} -> {to:?}"
        );
        assert!(same_favorite_state(&plugin(), a.as_bytes(), a.as_bytes()));
    }
}

/// Factory patches keep one favorite through playing and moved controls, and moving `item`
/// of `#cm=<section>` makes another. Rendering is paced: switching patches quickly
/// crashes Zebralette3.
pub(crate) fn playing_keeps_the_favorite(id: &str, names: &[&str], (section, item): (&str, &str)) {
    let catalog = crate::patch_catalog::load().unwrap();
    let patches: Vec<_> = names
        .iter()
        .map(|name| {
            catalog
                .iter()
                .find(|c| c.plugin_id == id && c.display.contains(&format!("/{name}.h2p")))
                .unwrap_or_else(|| panic!("{name} is not in the catalog"))
        })
        .collect();
    let key = PluginKey {
        id: id.into(),
        bundle_path: patches[0].bundle_path.to_string_lossy().into_owned(),
        ..plugin()
    };
    let _dll = crate::native_library::load().unwrap();
    let (host, id) = open(&key, 48000);
    let render = |events: &[u32]| {
        let processor = host
            .create_chain(id, &[], false, 48000, BLOCK as u32)
            .unwrap();
        let mut audio = unsafe { processor.audio_ref() };
        let mut output = [0.0; BLOCK * 2];
        for block in 0..40 {
            let events = if block == 0 { events } else { &[] };
            assert!(audio.process(events, &mut output, 2));
            host.pump();
            wait_one_block();
        }
        drop(processor);
        host.save_state(id).unwrap()
    };
    for patch in patches {
        host.load_state(id, &std::fs::read(&patch.path).unwrap())
            .unwrap();
        let saved = host.save_state(id).unwrap();
        for events in [
            vec![0x2090_3064],
            vec![0x2080_3000],
            vec![cc(1, 100)],
            vec![cc(74, 90), cc(11, 30)],
        ] {
            let played = render(&events);
            assert_ne!(played, saved, "playback no longer changes the state");
            assert!(
                same_favorite_state(&key, &saved, &played),
                "{}: {events:x?}",
                patch.display
            );
        }
        let text = std::str::from_utf8(&saved).unwrap();
        let heading = format!("\n#cm={section}\n");
        let (before, rest) = text.split_once(&heading).unwrap();
        let line = rest
            .lines()
            .find(|line| line.starts_with(&format!("{item}=")))
            .unwrap();
        let edited = rest.replacen(line, &format!("{item}=77.00"), 1);
        host.load_state(id, format!("{before}{heading}{edited}").as_bytes())
            .unwrap();
        let edited = host.save_state(id).unwrap();
        assert!(!same_favorite_state(&key, &saved, &edited));
    }
    host.destroy_instance(id);
}

#[test]
#[ignore = "requires installed Zebralette3 CLAP and cmrt's patch catalog"]
fn native_playing_keeps_the_favorite_and_edits_do_not() {
    playing_keeps_the_favorite(
        &plugin().id,
        &["Applicant Replicant", "CS01 Purity"],
        ("OSC1", "Vol"),
    );
}

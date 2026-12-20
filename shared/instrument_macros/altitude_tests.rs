use super::super::Instrument;

const LENGTH: usize = 22745;
const ASSIGNMENT_AMOUNTS: [std::ops::Range<usize>; 5] =
    [213..234, 294..310, 346..362, 378..394, 454..466];

fn set(state: &mut [u8], id: usize, value: f32) {
    let at = 124 + 4 * id;
    state[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

/// `macros` are each macro's name, value and whether it moves a parameter; `cutoff` is
/// parameter 7, which no macro moves.
pub(crate) fn state(macros: [(&str, f32, bool); 4], cutoff: f32) -> Vec<u8> {
    let mut state = vec![0; LENGTH];
    state[..4].copy_from_slice(&16120u32.to_le_bytes());
    state[12..16].copy_from_slice(&24u32.to_le_bytes());
    for id in ASSIGNMENT_AMOUNTS.into_iter().flatten() {
        set(&mut state, id, 0.5);
    }
    set(&mut state, 7, cutoff);
    for (i, (name, value, routed)) in macros.into_iter().enumerate() {
        set(&mut state, 1 + i, value);
        let at = LENGTH - 792 + 10 * i;
        state[at..at + name.len()].copy_from_slice(name.as_bytes());
        if routed {
            set(&mut state, 185 + i, 21.0 + i as f32);
            set(&mut state, 192 + 3 * i, 502.0 + i as f32);
            set(&mut state, 213 + 3 * i, 1.0);
        }
    }
    state
}

fn summary(state: &[u8]) -> Vec<(usize, f64, Option<String>)> {
    let instrument = Instrument::of("CLAP", "nakst.Altitude").unwrap();
    instrument
        .movable("CLAP", state)
        .unwrap()
        .into_iter()
        .map(|m| (m.number, m.position.unwrap(), m.name))
        .collect()
}

#[test]
fn macros_that_move_something_are_listed_with_the_patch_names() {
    // The saved values of `LD Hands Up Inc`, then those of `BA Bass Kit`.
    let hands_up = state(
        [
            ("Phaser", 0.0, true),
            ("HP", 0.0, true),
            ("Macro 3", 0.5, false),
            ("Macro 4", 0.5, false),
        ],
        0.4,
    );
    assert_eq!(
        summary(&hands_up),
        [(1, 0.0, Some("Phaser".into())), (2, 0.0, Some("HP".into()))]
    );
    let bass_kit = state(
        [
            ("Sqr", 0.17, true),
            ("PW", 0.465, true),
            ("Macro 3", 0.5, false),
            ("Macro 4", 0.5, false),
        ],
        0.4,
    );
    assert_eq!(
        summary(&bass_kit),
        [
            (1, f64::from(0.17f32), Some("Sqr".into())),
            (2, f64::from(0.465f32), Some("PW".into())),
        ]
    );
    // `PD Abduction` leaves every macro unused.
    let unused = ["Macro 1", "Macro 2", "Macro 3", "Macro 4"].map(|name| (name, 0.5, false));
    assert!(summary(&state(unused, 0.4)).is_empty());
}

#[test]
fn default_and_empty_names_count_as_unnamed() {
    let named = state(
        [
            ("Macro 1", 1.0, true),
            ("", 0.5, true),
            (" ", 0.5, true),
            // Another macro's default name was typed by the patch's author.
            ("Macro 1", 0.5, true),
        ],
        0.4,
    );
    let names: Vec<_> = summary(&named).into_iter().map(|m| m.2).collect();
    assert_eq!(names, [None, None, None, Some("Macro 1".into())]);
}

#[test]
fn only_the_clap_state_of_the_known_shape_is_read() {
    assert!(Instrument::of("VST3", "nakst.Altitude").is_none());
    assert!(Instrument::of("CLAP", "nakst.Apricot").is_none());
    let altitude = Instrument::Altitude;
    assert!(altitude.routed("CLAP", b"broken").is_none());
    assert_eq!(altitude.range(), (0.0, 1.0));
    assert!(altitude.parameter(1, "Macro 1"));
    assert!(!altitude.parameter(1, "Macro 10"));
}

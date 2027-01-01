use super::*;

const RATE: u32 = 48_000;
const FRAMES: usize = 480;

/// Note On of `velocity`, or Note Off for 0.
fn word(pitch: u8, velocity: u8) -> u32 {
    let status = if velocity > 0 {
        0x2090_0000
    } else {
        0x2080_0000
    };
    status | u32::from(pitch) << 8 | u32::from(velocity)
}

/// Plays `words`, then `seconds` of a square wave of `level`; the level of each block's end.
fn play(gain: &mut AutoGain, level: f32, words: &[u32], seconds: f32, drums: bool) -> Vec<f32> {
    (0..(seconds * 100.0).round() as usize)
        .map(|n| {
            let mut block = [level; FRAMES * 2];
            let words = if n == 0 { words } else { &[] };
            gain.process(&mut block, 2, words.iter().copied(), drums);
            block[FRAMES * 2 - 1]
        })
        .collect()
}

/// One note held for half a second, then silence; how loud it was at its end.
fn note(gain: &mut AutoGain, level: f32, velocity: u8) -> f32 {
    keys(gain, level, &[60], velocity, false)
}

fn keys(gain: &mut AutoGain, level: f32, pitches: &[u8], velocity: u8, drums: bool) -> f32 {
    let on: Vec<u32> = pitches.iter().map(|&p| word(p, velocity)).collect();
    let off: Vec<u32> = pitches.iter().map(|&p| word(p, 0)).collect();
    let heard = *play(gain, level, &on, 0.5, drums).last().unwrap();
    play(gain, 0.0, &off, 0.5, drums);
    heard
}

fn near(a: f32, b: f32) -> bool {
    (a / b).log10().abs() * 20.0 < 0.5
}

#[test]
fn quiet_and_loud_patches_end_up_equally_loud() {
    let mut gain = AutoGain::new(RATE);
    for level in [0.02, 1.0, 0.05, 0.3] {
        gain.forget();
        let heard = note(&mut gain, level, 100);
        assert!(near(heard, RMS), "{level} is heard at {heard}");
    }
}

#[test]
fn a_loud_patch_after_a_quiet_one_is_down_within_a_millisecond() {
    let mut gain = AutoGain::new(RATE);
    note(&mut gain, 0.01, 100);
    gain.forget();
    let mut block = [1.0; FRAMES * 2];
    gain.process(&mut block, 2, [word(60, 100)].into_iter(), false);
    let after = &block[(RATE as f32 * FALL) as usize * 2..];
    assert!(after.iter().all(|s| *s <= PEAK * 1.001), "{}", after[0]);
}

#[test]
fn a_slow_patch_after_a_loud_one_is_not_held_down() {
    let mut gain = AutoGain::new(RATE);
    note(&mut gain, 1.0, 100);
    assert!(gain.gain < 0.2);
    gain.forget();
    for n in 1..=50 {
        let on = [word(60, 100)];
        let heard = play(
            &mut gain,
            0.001 * n as f32,
            if n == 1 { &on } else { &[] },
            0.01,
            false,
        );
        assert_eq!(heard, [0.001 * n as f32]);
    }
}

#[test]
fn softer_notes_stay_softer() {
    let mut gain = AutoGain::new(RATE);
    let hard = note(&mut gain, 0.1, 100);
    let soft = note(&mut gain, 0.05, 50);
    assert!(near(soft, hard / 2.0), "{hard} {soft}");
}

#[test]
fn one_note_after_a_chord_is_brought_up_but_a_drum_keeps_the_balance() {
    let mut gain = AutoGain::new(RATE);
    keys(&mut gain, 0.09, &[60, 64, 67], 100, false);
    let single = note(&mut gain, 0.03, 100);
    assert!(near(single, RMS), "{single}");

    let mut gain = AutoGain::new(RATE);
    let kick = keys(&mut gain, 0.09, &[36, 42], 100, true);
    let hat = keys(&mut gain, 0.03, &[42], 100, true);
    assert!(near(hat, kick / 3.0), "{kick} {hat}");
}

#[test]
fn a_fading_or_released_note_is_not_brought_up() {
    let mut gain = AutoGain::new(RATE);
    play(&mut gain, 0.1, &[word(60, 100)], 0.5, false);
    let before = gain.gain;
    play(&mut gain, 0.01, &[], 1.0, false);
    assert_eq!(gain.gain, before);
    play(&mut gain, 0.005, &[word(60, 0)], 1.0, false);
    assert_eq!(gain.gain, before);
}

#[test]
fn a_slow_attack_is_not_flattened() {
    let mut gain = AutoGain::new(RATE);
    let on = [word(60, 100)];
    // One second from silence to 0.05.
    for n in 1..=100 {
        play(
            &mut gain,
            0.0005 * n as f32,
            if n == 1 { &on } else { &[] },
            0.01,
            false,
        );
        assert!(gain.gain <= 1.0, "raised to {} at {n}0 ms", gain.gain);
    }
    let held = play(&mut gain, 0.05, &[], 1.0, false);
    assert!(near(*held.last().unwrap(), RMS));
}

#[test]
fn a_silent_or_broken_plugin_leaves_a_usable_gain() {
    let mut gain = AutoGain::new(RATE);
    play(&mut gain, 0.0, &[word(60, 100)], 0.5, false);
    assert_eq!(gain.gain, 1.0);
    let broken = play(&mut gain, f32::NAN, &[], 0.1, false);
    assert!(broken.iter().all(|s| *s == 0.0));
    assert!(near(note(&mut gain, 0.1, 100), RMS));
}

#[test]
fn the_limiter_holds_the_ceiling_and_leaves_what_is_under_it() {
    let mut limiter = Limiter::new(RATE);
    let mut quiet = [0.5, -0.8, 0.1, 0.0];
    limiter.process(&mut quiet, 2);
    assert_eq!(quiet, [0.5, -0.8, 0.1, 0.0]);
    let mut loud = [4.0, -2.0, 0.5, 0.5];
    limiter.process(&mut loud, 2);
    assert!((loud[0] - CEILING).abs() < 1e-5 && (loud[1] + CEILING / 2.0).abs() < 1e-5);
    assert!(loud[2] < 0.12, "lets go slowly: {}", loud[2]);
    let mut later = vec![0.5; RATE as usize * 4];
    limiter.process(&mut later, 2);
    assert!((later[later.len() - 1] - 0.5).abs() < 0.001);
}

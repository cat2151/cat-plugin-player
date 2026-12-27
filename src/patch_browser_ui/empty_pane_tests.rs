//! Roles and presets without patches are not painted, so no click lands on an empty list.
use super::*;
use crate::patch_browser_catalog::{Snapshot, tests::candidate};

fn painted(browser: &mut Browser, ctx: &egui::Context) -> Vec<String> {
    let output = crate::egui_frame::headless(ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(900.0, 700.0),
            )),
            ..Default::default()
        },
        |ui| browser.show(ui, None, &"test".into()),
    ));
    output
        .shapes
        .iter()
        .filter_map(|shape| match &shape.shape {
            egui::Shape::Text(text) => Some(text.galley.text().to_owned()),
            _ => None,
        })
        .collect()
}

fn kick_only() -> Browser {
    let snapshot =
        Snapshot::build(vec![candidate("a", "Alpha", "Kick 1", Some("Drum"))], &[]).unwrap();
    Browser {
        open: true,
        snapshot: Some(snapshot),
        ..Default::default()
    }
}

#[test]
fn empty_roles_and_builtin_presets_are_not_painted() {
    let ctx = egui::Context::default();
    let mut browser = kick_only();
    let drum = FilterGroup::ALL
        .iter()
        .position(|group| group.role() == Some(cmrt_patches::PatchRole::Drum))
        .unwrap();
    browser.role = drum;
    browser.filter(false);
    let texts = painted(&mut browser, &ctx);
    let snapshot = browser.snapshot.as_ref().unwrap();
    let mut hidden_roles = 0;
    for (role, group) in FilterGroup::ALL.iter().enumerate() {
        let listed = browser.listing.role(role);
        hidden_roles += usize::from(!listed);
        assert_eq!(
            texts.iter().any(|text| text == group.label()),
            listed,
            "{}",
            group.label()
        );
    }
    assert!(hidden_roles > 0, "fixture must contain an empty role");
    let presets = &snapshot.presets[drum];
    let mut hidden_presets = 0;
    for (index, preset) in presets.iter().enumerate().skip(1) {
        let listed = !preset.matches.is_empty();
        assert_eq!(browser.listing.preset(drum, index), listed);
        hidden_presets += usize::from(!listed);
        assert_eq!(texts.contains(&preset.label), listed, "{}", preset.label);
    }
    assert!(hidden_presets > 0, "fixture must contain an empty preset");
}

#[test]
fn restored_empty_role_or_preset_falls_back_to_a_listed_one() {
    let mut browser = kick_only();
    let lead = FilterGroup::ALL
        .iter()
        .position(|group| group.role() == Some(cmrt_patches::PatchRole::Lead))
        .unwrap();
    browser.role = lead;
    browser.preset = 1;
    browser.filter(false);
    assert_eq!((browser.role, browser.preset), (0, 0));
    assert_eq!(browser.results.len(), 1);

    let drum = FilterGroup::ALL
        .iter()
        .position(|group| group.role() == Some(cmrt_patches::PatchRole::Drum))
        .unwrap();
    let empty = browser.snapshot.as_ref().unwrap().presets[drum]
        .iter()
        .position(|preset| preset.matches.is_empty())
        .unwrap();
    browser.role = drum;
    browser.preset = empty;
    browser.filter(false);
    assert_eq!((browser.role, browser.preset), (drum, 0));
    assert_eq!(browser.results.len(), 1);
}

#[test]
fn user_preset_without_patches_stays_listed_for_delete() {
    let users = cmrt_patch_select::prepare_user_presets(vec![("bass".into(), "zebra".into())]);
    let snapshot = Snapshot::build(
        vec![candidate("a", "Alpha", "Sub Bass", Some("Bass"))],
        &users,
    )
    .unwrap();
    let bass = FilterGroup::ALL
        .iter()
        .position(|group| group.role() == Some(cmrt_patches::PatchRole::Bass))
        .unwrap();
    let user = snapshot.presets[bass]
        .iter()
        .position(|preset| preset.is_user)
        .unwrap();
    assert!(snapshot.presets[bass][user].matches.is_empty());
    assert!(snapshot.listing("").preset(bass, user));
}

#[test]
fn solo_hides_presets_of_other_plugins_and_leaves_a_hidden_choice() {
    let snapshot = Snapshot::build(
        vec![
            candidate("dexed", "Dexed", "01 KICK", None),
            candidate("surge", "Surge XT", "Snare 1", None),
        ],
        &[],
    )
    .unwrap();
    let drum = FilterGroup::ALL
        .iter()
        .position(|group| group.role() == Some(cmrt_patches::PatchRole::Drum))
        .unwrap();
    let snare = snapshot.presets[drum]
        .iter()
        .position(|preset| preset.label == "snare")
        .unwrap();
    assert!(snapshot.listing("").preset(drum, snare));
    assert!(
        snapshot.listing("snare").preset(drum, snare),
        "free text is ignored"
    );
    assert!(!snapshot.listing("plugin:dexed").preset(drum, snare));
    assert!(!snapshot.listing("-plugin:surgext").preset(drum, snare));
    let mut browser = Browser {
        open: true,
        snapshot: Some(snapshot),
        role: drum,
        preset: snare,
        ..Default::default()
    };
    browser.filter(false);
    assert_eq!(browser.preset, snare);
    browser.query = "plugin:dexed".into();
    browser.filter(true);
    assert_eq!((browser.role, browser.preset), (drum, 0));
    assert_eq!(browser.results.len(), 1);
}

#[test]
fn brackets_step_through_listed_types_and_wrap() {
    let snapshot = Snapshot::build(
        vec![
            candidate("dexed", "Dexed", "01 KICK", None),
            candidate("surge", "Surge XT", "Snare 1", None),
        ],
        &[],
    )
    .unwrap();
    let drum = FilterGroup::ALL
        .iter()
        .position(|group| group.role() == Some(cmrt_patches::PatchRole::Drum))
        .unwrap();
    let position = |label: &str| {
        snapshot.presets[drum]
            .iter()
            .position(|preset| preset.label == label)
            .unwrap()
    };
    let (kick, snare) = (position("kick"), position("snare"));
    assert!(!snapshot.listing("").preset(drum, position("hi-hat")));
    let mut browser = Browser {
        open: true,
        snapshot: Some(snapshot),
        role: drum,
        ..Default::default()
    };
    browser.filter(false);
    let ctx = egui::Context::default();
    let mut press = |key: Key| {
        let event = egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        let _ = painted(&mut browser, &ctx);
        let _ = crate::egui_frame::headless(ctx.run_ui(
            egui::RawInput {
                events: vec![event],
                ..Default::default()
            },
            |ui| browser.show(ui, None, &"test".into()),
        ));
        (browser.preset, browser.results.len())
    };
    assert_eq!(press(Key::CloseBracket), (kick, 1));
    assert_eq!(
        press(Key::CloseBracket),
        (snare, 1),
        "hidden hi-hat is skipped"
    );
    assert_eq!(press(Key::CloseBracket), (0, 2), "wraps to ALL");
    assert_eq!(
        press(Key::OpenBracket),
        (snare, 1),
        "wraps back to the last"
    );
}

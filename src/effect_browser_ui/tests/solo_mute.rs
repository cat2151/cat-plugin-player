use super::*;

#[test]
fn solo_mute_shortcut_filters_effects_by_plugin_and_applies_toggles() {
    let ctx = egui::Context::default();
    let mut browser = browser();
    frame(&mut browser, &ctx, vec![]);
    frame(&mut browser, &ctx, vec![key(Key::M)]);
    assert_eq!(browser.solo_draft.as_deref(), Some(""));

    frame(&mut browser, &ctx, vec![key(Key::S)]);
    assert!(browser.solo_draft.is_none());
    assert_eq!(browser.query, "plugin:surge");
    assert_eq!(
        browser.results.len(),
        3,
        "solo by plugin name leaves only Surge effects"
    );
    assert!(
        browser
            .results
            .iter()
            .all(|&index| browser.candidates[index].plugin_name == "Surge")
    );

    frame(&mut browser, &ctx, vec![key(Key::M)]);
    frame(
        &mut browser,
        &ctx,
        vec![egui::Event::Key {
            key: Key::D,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::SHIFT,
        }],
    );
    assert_eq!(browser.query, "-plugin:dragonfly");
    assert_eq!(browser.results.len(), 3);
}

#[test]
fn solo_mute_cancel_preserves_query_and_shortcut_does_not_capture_search_input() {
    let ctx = egui::Context::default();
    let mut browser = browser();
    browser.query = "hall".into();
    browser.filter(false);
    frame(&mut browser, &ctx, vec![]);
    let results = browser.results.clone();

    frame(&mut browser, &ctx, vec![key(Key::M)]);
    frame(&mut browser, &ctx, vec![key(Key::Escape)]);
    assert!(browser.solo_draft.is_none());
    assert_eq!(browser.query, "hall");
    assert_eq!(browser.results, results);

    ctx.memory_mut(|memory| memory.request_focus(egui::Id::unique("effect_browser_search")));
    frame(
        &mut browser,
        &ctx,
        vec![key(Key::M), egui::Event::Text("m".into())],
    );
    assert!(browser.solo_draft.is_none());
    assert_eq!(browser.query, "hallm");
}

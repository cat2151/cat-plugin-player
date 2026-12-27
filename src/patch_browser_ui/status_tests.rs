use super::*;
use crate::status_line::StatusLine;

#[test]
fn patch_names_with_warning_words_do_not_create_a_success_footer() {
    let ctx = egui::Context::default();
    let mut browser = Browser {
        open: true,
        snapshot: Some(
            Snapshot::build(vec![candidate("a", "Alpha", "Error Bass", None)], &[]).unwrap(),
        ),
        ..Default::default()
    };
    browser.filter(false);
    browser.select(0);
    browser.requests.applied = Some(
        browser
            .requests
            .selected
            .as_ref()
            .unwrap()
            .candidate
            .clone(),
    );
    let (texts, _) = draw(&mut browser, &ctx, "Browse patch: Alpha — Error Bass");
    assert!(!texts.iter().any(|text| text.starts_with("Browse patch:")));
    let (texts, _) = draw(&mut browser, &ctx, preparing("Error Bass"));
    assert!(
        !texts
            .iter()
            .any(|text| text.starts_with("Preparing browse patch:"))
    );
    let (texts, _) = draw(
        &mut browser,
        &ctx,
        "Browse patch: Alpha — Error Bass; applied, saving failed: disk full",
    );
    assert!(texts.iter().any(|text| text.contains("saving failed:")));
}

fn preparing(patch: &str) -> StatusLine {
    StatusLine::new(
        "status_patch_preparing",
        &[("plugin", "Alpha"), ("patch", patch)],
    )
}

fn draw(
    browser: &mut Browser,
    ctx: &egui::Context,
    status: impl Into<StatusLine>,
) -> (Vec<String>, f32) {
    let status = status.into();
    let output = crate::egui_frame::headless(ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(900.0, 700.0),
            )),
            ..Default::default()
        },
        |ui| browser.show(ui, None, &status),
    ));
    let texts = output
        .shapes
        .iter()
        .filter_map(|shape| match &shape.shape {
            egui::Shape::Text(text) => Some(text.galley.text().to_owned()),
            _ => None,
        })
        .collect();
    let height = ctx.data(|data| {
        data.get_temp::<[egui::Rect; 3]>(egui::Id::unique("browser_panes"))
            .unwrap()[2]
            .height()
    });
    (texts, height)
}

#[test]
fn ordinary_success_reclaims_footer_and_pending_identity_pink_and_errors_remain() {
    let ctx = egui::Context::default();
    let mut browser = browser();
    browser.select(0);
    browser.requests.applied = Some(
        browser
            .requests
            .selected
            .as_ref()
            .unwrap()
            .candidate
            .clone(),
    );
    browser.requests.desired = None;
    draw(&mut browser, &ctx, "Browse patch: Alpha — Bass");
    let (texts, normal_height) = draw(&mut browser, &ctx, "Browse patch: Alpha — Bass");
    assert!(!texts.iter().any(|text| text.contains("Selected:")
        || text.contains("Last applied:")
        || text.contains("Browse patch:")));
    browser.requests.applied.as_mut().unwrap().path = "X:/different/state".into();
    let (texts, pending_height) = draw(&mut browser, &ctx, preparing("Bass"));
    assert!(
        texts
            .iter()
            .any(|text| text.starts_with("Not yet applied:") && text.contains("playing:"))
    );
    assert!(normal_height > pending_height + 10.0);
    browser.requests.desired = browser.requests.selected.clone();
    browser.requests.next().unwrap();
    let (texts, _) = draw(&mut browser, &ctx, preparing("Bass"));
    assert!(
        texts
            .iter()
            .any(|text| text == "Loading, please wait: Bass")
    );
    assert!(
        !texts
            .iter()
            .any(|text| text.starts_with("Not yet applied:"))
    );
    browser.requests.ready().unwrap();
    let (texts, _) = draw(&mut browser, &ctx, "Loading Browse patch: Alpha...");
    assert!(
        texts
            .iter()
            .any(|text| text == "Loading, please wait: Bass")
    );
    browser.select(1);
    let (texts, _) = draw(&mut browser, &ctx, "Browse patch: Alpha — Bass");
    assert!(
        texts
            .iter()
            .any(|text| text.starts_with("Not yet applied: Beta — Heavy")
                && text.contains("Alpha — Bass"))
    );
    assert!(
        texts
            .iter()
            .any(|text| text == "Space: confirm sample load")
    );
    assert!(
        !texts
            .iter()
            .any(|text| text.starts_with("Loading, please wait:"))
    );
    assert!(browser.requests.desired.is_none());
    browser.requests.finish(false);
    let (texts, _) = draw(&mut browser, &ctx, "Browse patch failed: test state error");
    assert!(texts.iter().any(|text| text.contains("test state error")));
    browser.select(0);
    browser.requests.applied = Some(
        browser
            .requests
            .selected
            .as_ref()
            .unwrap()
            .candidate
            .clone(),
    );
    let (texts, _) = draw(
        &mut browser,
        &ctx,
        "Browse patch: Alpha — Bass; applied, saving failed: disk full",
    );
    assert!(
        texts
            .iter()
            .any(|text| text.contains("applied, saving failed: disk full"))
    );
    assert!(
        !texts
            .iter()
            .any(|text| text.starts_with("Not yet applied:"))
    );
    browser.store = Some(Store::load(&Err("test config unavailable".into())));
    let (texts, _) = draw(&mut browser, &ctx, "Browse patch: Alpha — Bass");
    assert!(texts.iter().any(|text| text.contains("Saved conditions:")));
}

#[test]
fn japanese_failures_still_show_the_warning_line() {
    let ctx = egui::Context::default();
    let mut browser = browser();
    let status = crate::i18n::testing::japanese(|| {
        StatusLine::new("status_patch_failed", &[("error", "test state error")])
    });
    let (texts, _) = draw(&mut browser, &ctx, status.clone());
    assert!(
        texts.iter().any(|text| *text == status.as_str()),
        "{texts:?}"
    );
    assert!(!status.as_str().contains("failed"));
}

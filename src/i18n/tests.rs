use super::*;
use clap::Parser;

#[test]
fn checked_in_catalogs_have_identical_contracts() {
    let catalogs = catalog::load().unwrap();
    assert!(!catalogs.en.is_empty());
    assert!(catalogs.en.keys().eq(catalogs.ja.keys()));
    for (key, text) in &catalogs.en {
        assert_eq!(
            placeholders(text).unwrap(),
            placeholders(&catalogs.ja[key]).unwrap(),
            "{key}"
        );
    }
}

#[test]
fn mismatched_catalogs_are_rejected() {
    let map = |pairs: &[(&str, &str)]| {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect::<BTreeMap<_, _>>()
    };
    let en = map(&[("a", "Show {$pane}")]);
    assert!(catalog::validate(&map(&[("a", "{$pane}を表示")]), &en, "ja").is_ok());
    assert!(catalog::validate(&map(&[("b", "{$pane}")]), &en, "ja").is_err());
    assert!(catalog::validate(&map(&[("a", "{$other}")]), &en, "ja").is_err());
    assert!(catalog::validate(&map(&[("a", "{$pane")]), &en, "ja").is_err());
}

#[test]
fn render_fills_placeholders_once() {
    assert_eq!(
        render("dock_show", &[("pane", "Routing"), ("key", "R")]),
        "Show Routing (R)"
    );
    // A value that looks like a placeholder is inserted as is.
    assert_eq!(
        render("dock_show", &[("pane", "{$key}"), ("key", "R")]),
        "Show {$key} (R)"
    );
}

#[test]
fn tests_default_to_english_and_japanese_is_per_thread() {
    assert_eq!(language(), Language::En);
    assert_eq!(t("dock_float"), "Float");
    let inside = testing::japanese(|| {
        let other = std::thread::spawn(|| t("dock_float")).join().unwrap();
        (language(), t("dock_float"), other)
    });
    assert_eq!(inside, (Language::Ja, "別窓", "Float"));
    assert_eq!(t("dock_float"), "Float");
}

#[test]
fn japanese_is_the_primary_language() {
    assert!(is_japanese(0x0411));
    assert!(!is_japanese(0x0409));
}

#[test]
fn lang_option_accepts_only_ja_and_en() {
    let parse = |args: &[&str]| crate::cli::Cli::try_parse_from(args).map(|cli| cli.lang);
    assert_eq!(parse(&["app"]).unwrap(), None);
    assert_eq!(parse(&["app", "--lang", "ja"]).unwrap(), Some(Language::Ja));
    assert_eq!(parse(&["app", "--lang", "en"]).unwrap(), Some(Language::En));
    for args in [
        &["app", "--lang", "fr"][..],
        &["app", "--lang"],
        &["app", "--lang", "ja", "--lang", "en"],
    ] {
        assert!(parse(args).is_err(), "{args:?}");
    }
}

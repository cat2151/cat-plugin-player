use super::*;

pub(super) const EMBEDDED: [(&str, &str); 2] = [
    ("en", include_str!("../../locales/en.toml")),
    ("ja", include_str!("../../locales/ja.toml")),
];

pub(super) struct Catalogs {
    pub(super) en: BTreeMap<String, String>,
    pub(super) ja: BTreeMap<String, String>,
}

fn parse(source: &str, name: &str) -> Result<BTreeMap<String, String>, String> {
    toml::from_str(source).map_err(|e| format!("{name}.toml: {e}"))
}

/// `messages` must have exactly the keys of `reference`, each with the same placeholders.
pub(super) fn validate(
    messages: &BTreeMap<String, String>,
    reference: &BTreeMap<String, String>,
    name: &str,
) -> Result<(), String> {
    if messages.keys().ne(reference.keys()) {
        return Err(format!("{name}.toml: translation keys differ from en.toml"));
    }
    for (key, text) in messages {
        let actual = placeholders(text).map_err(|e| format!("{name}.toml: {key}: {e}"))?;
        if actual != placeholders(&reference[key])? {
            return Err(format!("{name}.toml: placeholder mismatch: {key}"));
        }
    }
    Ok(())
}

pub(super) fn load() -> Result<Catalogs, String> {
    let en = parse(EMBEDDED[0].1, EMBEDDED[0].0)?;
    let ja = parse(EMBEDDED[1].1, EMBEDDED[1].0)?;
    validate(&en, &en, "en")?;
    validate(&ja, &en, "ja")?;
    Ok(Catalogs { en, ja })
}

//! Screen text in Japanese or English, fixed for the whole process.
//!
//! The language is the OS UI language unless `--lang` chose one. Both catalogs are
//! embedded and parsed on the first `t()`, not at startup.
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};

mod catalog;

#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub enum Language {
    Ja,
    En,
}

static CHOSEN: OnceLock<Language> = OnceLock::new();
static CATALOGS: OnceLock<catalog::Catalogs> = OnceLock::new();

/// Keeps the `--lang` choice; without one the OS language is read on first use.
pub fn choose(language: Option<Language>) {
    if let Some(language) = language {
        let _ = CHOSEN.set(language);
    }
}

fn placeholders(text: &str) -> Result<BTreeSet<String>, String> {
    let mut result = BTreeSet::new();
    let mut rest = text;
    while let Some((_, tail)) = rest.split_once("{$") {
        let (name, tail) = tail.split_once('}').ok_or("Unclosed placeholder")?;
        if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return Err(format!("Invalid placeholder: {name}"));
        }
        result.insert(name.to_owned());
        rest = tail;
    }
    Ok(result)
}

/// `language` is a Windows LANGID; only its primary language is compared.
pub fn is_japanese(language: u16) -> bool {
    language & 0x3ff == 0x11
}

fn os_language() -> Language {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetUserDefaultUILanguage() -> u16;
    }
    if is_japanese(unsafe { GetUserDefaultUILanguage() }) {
        Language::Ja
    } else {
        Language::En
    }
}

/// Tests always start in English so existing assertions read the English text.
fn default_language() -> Language {
    if cfg!(test) {
        Language::En
    } else {
        os_language()
    }
}

pub fn language() -> Language {
    #[cfg(test)]
    if let Some(language) = testing::OVERRIDE.get() {
        return language;
    }
    *CHOSEN.get_or_init(default_language)
}

fn messages(language: Language) -> &'static BTreeMap<String, String> {
    let catalogs =
        CATALOGS.get_or_init(|| catalog::load().unwrap_or_else(|error| panic!("{error}")));
    match language {
        Language::Ja => &catalogs.ja,
        Language::En => &catalogs.en,
    }
}

fn lookup(language: Language, key: &str) -> &'static str {
    messages(language)
        .get(key)
        .unwrap_or_else(|| panic!("Missing translation key: {key}"))
}

pub fn t(key: &str) -> &'static str {
    lookup(language(), key)
}

/// `[English, Japanese]` of `key`, for search that accepts either language whatever is shown.
pub fn every(key: &str) -> [&'static str; 2] {
    [Language::En, Language::Ja].map(|language| lookup(language, key))
}

pub fn render(key: &str, values: &[(&str, &str)]) -> String {
    render_in(language(), key, values)
}

/// `[English, Japanese]` of `render`, like `every`.
pub fn render_every(key: &str, values: &[(&str, &str)]) -> [String; 2] {
    [Language::En, Language::Ja].map(|language| render_in(language, key, values))
}

fn render_in(language: Language, key: &str, values: &[(&str, &str)]) -> String {
    // One pass: a value that looks like a placeholder (a plugin name, say) stays literal.
    let mut output = String::new();
    let mut rest = lookup(language, key);
    while let Some((head, tail)) = rest.split_once("{$") {
        output.push_str(head);
        let (name, tail) = tail.split_once('}').expect("Validated placeholder");
        let value = values
            .iter()
            .find(|(key, _)| *key == name)
            .unwrap_or_else(|| panic!("Missing argument {name} for {key}"));
        output.push_str(value.1);
        rest = tail;
    }
    output.push_str(rest);
    output
}

/// Japanese needs a font egui lacks; it is loaded once and draws from the next frame on.
pub fn add_font(ctx: &eframe::egui::Context) {
    if language() == Language::Ja {
        crate::japanese_font::add(ctx);
    }
}

#[cfg(test)]
pub mod testing {
    use super::Language;
    use std::cell::Cell;

    thread_local! {
        pub(super) static OVERRIDE: Cell<Option<Language>> = const { Cell::new(None) };
    }

    /// Runs `f` with this thread's text in Japanese.
    pub fn japanese<R>(f: impl FnOnce() -> R) -> R {
        struct Restore(Option<Language>);
        impl Drop for Restore {
            fn drop(&mut self) {
                OVERRIDE.set(self.0);
            }
        }
        let _restore = Restore(OVERRIDE.replace(Some(Language::Ja)));
        f()
    }

    /// `(en, ja)` of each key starting with `prefix` whose two texts differ.
    pub fn translated(prefix: &str) -> Vec<(&'static str, &'static str)> {
        let ja = super::messages(Language::Ja);
        (super::messages(Language::En).iter())
            .filter(|(key, en)| key.starts_with(prefix) && **en != ja[*key])
            .map(|(key, en)| (en.as_str(), ja[key].as_str()))
            .collect()
    }

    /// Every key starting with `prefix`.
    pub fn keys(prefix: &str) -> Vec<&'static str> {
        (super::messages(Language::En).keys())
            .filter(|key| key.starts_with(prefix))
            .map(String::as_str)
            .collect()
    }

    pub fn painted_texts(output: &eframe::egui::FullOutput) -> Vec<String> {
        (output.shapes.iter())
            .filter_map(|c| match &c.shape {
                eframe::egui::Shape::Text(t) => Some(t.galley.job.text.clone()),
                _ => None,
            })
            .collect()
    }

    /// Fails if any English text of the keys under `prefixes` was painted.
    pub fn no_english(output: &eframe::egui::FullOutput, prefixes: &[&str]) {
        let painted = painted_texts(output);
        for prefix in prefixes {
            for (english, _) in translated(prefix) {
                assert!(!painted.iter().any(|t| t == english), "{english}");
            }
        }
    }
}

#[cfg(test)]
mod literal_tests;
#[cfg(test)]
mod tests;

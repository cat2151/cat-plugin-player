//! The status line in the screen language, beside its English text.
//!
//! error.log and the browsers' warning lines pick failures by English words
//! (`error_log::is_error`), so they read `english()`, never the shown text.
use std::fmt;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct StatusLine {
    /// Catalog key of the first part; `None` for untranslated text.
    key: Option<&'static str>,
    shown: String,
    english: String,
}

impl StatusLine {
    pub(crate) fn new(key: &'static str, values: &[(&str, &str)]) -> Self {
        let [english, japanese] = crate::i18n::render_every(key, values);
        let shown = match crate::i18n::language() {
            crate::i18n::Language::Ja => japanese,
            crate::i18n::Language::En => english.clone(),
        };
        Self {
            key: Some(key),
            shown,
            english,
        }
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.shown
    }

    pub(crate) fn key(&self) -> Option<&'static str> {
        self.key
    }

    pub(crate) fn english(&self) -> &str {
        &self.english
    }

    pub(crate) fn push(&mut self, tail: Self) {
        self.shown.push_str(&tail.shown);
        self.english.push_str(&tail.english);
    }
}

/// Text that has no translation (a lower layer's error, say) reads the same in both.
impl From<String> for StatusLine {
    fn from(text: String) -> Self {
        Self {
            key: None,
            shown: text.clone(),
            english: text,
        }
    }
}

impl From<&str> for StatusLine {
    fn from(text: &str) -> Self {
        text.to_owned().into()
    }
}

impl std::ops::Deref for StatusLine {
    type Target = str;

    fn deref(&self) -> &str {
        &self.shown
    }
}

impl fmt::Display for StatusLine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.shown)
    }
}

impl PartialEq<str> for StatusLine {
    fn eq(&self, other: &str) -> bool {
        self.shown == other
    }
}

impl PartialEq<&str> for StatusLine {
    fn eq(&self, other: &&str) -> bool {
        self.shown == *other
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn japanese_status_keeps_its_english_for_the_error_log() {
        let status = crate::i18n::testing::japanese(|| {
            let mut status = StatusLine::new("status_patch_failed", &[("error", "boom")]);
            status.push(StatusLine::new("status_no_audio", &[("error", "device")]));
            status
        });
        assert_eq!(
            status.english(),
            "Browse patch failed: boom; no audio: device"
        );
        assert!(crate::error_log::is_error(status.english()));
        assert!(!status.as_str().contains("failed"));
        assert!(status.as_str().contains("boom") && status.as_str().contains("device"));
    }

    /// A missing key panics only when that status is set, so check every one here.
    #[test]
    fn every_status_key_is_in_the_catalog() {
        fn sources(dir: &std::path::Path, found: &mut Vec<std::path::PathBuf>) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    sources(&path, found);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    found.push(path);
                }
            }
        }
        let mut files = Vec::new();
        sources(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
            &mut files,
        );
        let key = regex::Regex::new(r#""(status_[a-z0-9_]+)""#).unwrap();
        let known = crate::i18n::testing::keys("status_");
        let mut used = std::collections::BTreeSet::new();
        for file in files {
            let source = std::fs::read_to_string(&file).unwrap();
            used.extend(key.captures_iter(&source).map(|c| c[1].to_owned()));
        }
        let missing: Vec<_> = used
            .iter()
            .filter(|k| !known.contains(&k.as_str()))
            .collect();
        assert!(missing.is_empty(), "{missing:?}");
        let unused: Vec<_> = known.iter().filter(|k| !used.contains(**k)).collect();
        assert!(unused.is_empty(), "{unused:?}");
    }

    #[test]
    fn untranslated_text_is_the_same_in_both() {
        let status = StatusLine::from("native error");
        assert_eq!(status, "native error");
        assert_eq!(status.english(), "native error");
    }
}

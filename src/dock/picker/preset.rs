//! `layout-presets.toml`: named layouts in the form of `layout-auto.toml`. One that does not
//! read stays in the list with its error, so the others can still be chosen.
use super::{Dock, file};
use crate::i18n::{render, t};
use std::path::{Path, PathBuf};

const FILE: &str = "layout-presets.toml";
const EMBEDDED: &str = include_str!("../../../layout-presets.toml");

pub(in crate::dock) struct Preset {
    pub(in crate::dock) name: String,
    /// The layout's tables, `[root]` and `[[window]]`; why it has none when it does not read.
    pub(in crate::dock) layout: Result<toml::Table, String>,
}

impl Preset {
    pub(in crate::dock) fn read(&self) -> Result<Dock, String> {
        (self.layout.clone())
            .and_then(|layout| read(&layout))
            .map_err(|error| format!("{}: {error}", self.name))
    }
}

fn read(layout: &toml::Table) -> Result<Dock, String> {
    toml::to_string(layout)
        .map_err(|error| error.to_string())
        .and_then(|text| file::read(&text))
}

/// The presets of the repository that built this exe when the exe is inside it, so an edit
/// shows the next time the list opens; otherwise the copy built into the exe.
pub(in crate::dock) fn load() -> Result<Vec<Preset>, String> {
    match repository_file() {
        Some(path) => std::fs::read_to_string(&path)
            .map_err(|error| format!("{}: {error}", path.display()))
            .and_then(|text| parse(&text)),
        None => parse(EMBEDDED),
    }
}

fn repository_file() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let is_repository = |dir: &Path| dir.join("Cargo.toml").is_file() && dir.join(FILE).is_file();
    exe.ancestors()
        .find(|dir| is_repository(dir))
        .map(|dir| dir.join(FILE))
}

pub(in crate::dock) fn parse(text: &str) -> Result<Vec<Preset>, String> {
    let error = |error: String| format!("{FILE}: {error}");
    let misplaced = |key: &str| render("dock_layout_misplaced", &[("key", key)]);
    let root: toml::Table = toml::from_str(text).map_err(|e| error(e.to_string()))?;
    let mut presets = vec![];
    for (key, value) in root {
        match (key.as_str(), value) {
            ("preset", toml::Value::Array(items)) => presets = items,
            _ => return Err(error(misplaced(&key))),
        }
    }
    let preset = |(index, preset)| {
        let toml::Value::Table(mut layout) = preset else {
            return Err(error(misplaced("preset")));
        };
        Ok(match layout.remove("name") {
            Some(toml::Value::String(name)) if !name.trim().is_empty() => Preset {
                name,
                // Read now, so the row of one that does not read is marked before it is chosen.
                layout: read(&layout).map(|_| layout),
            },
            _ => Preset {
                name: format!("#{}", index + 1),
                layout: Err(t("layout_preset_name").into()),
            },
        })
    };
    presets.into_iter().enumerate().map(preset).collect()
}

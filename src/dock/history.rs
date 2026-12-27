//! Layouts kept in `layouts\` beside `layout-auto.toml`, one file per layout named
//! `{local time}_{NNN}.toml`. A layout already kept is not kept again; its file keeps the
//! layout's text and may start with a top-level `name` and `pinned`. The processes sharing the
//! directory take turns on its `.lock`.
use super::{Dock, file};
use std::{
    fs,
    io::{self, ErrorKind},
    path::{Path, PathBuf},
};

const DIRECTORY: &str = "layouts";

pub(super) struct Entry {
    pub timestamp: String,
    pub path: PathBuf,
    pub snapshot: Result<Snapshot, String>,
}

pub(super) struct Snapshot {
    pub name: Option<String>,
    pub pinned: bool,
    pub layout: toml::Table,
}

impl Entry {
    pub fn name(&self) -> Option<&str> {
        self.snapshot.as_ref().ok()?.name.as_deref()
    }

    pub fn pinned(&self) -> bool {
        self.snapshot.as_ref().is_ok_and(|snapshot| snapshot.pinned)
    }
}

/// The directory of the layouts kept for the layout file at `layout_file`.
pub(super) fn beside(layout_file: &Path) -> PathBuf {
    layout_file.with_file_name(DIRECTORY)
}

fn snapshot(text: &str) -> io::Result<Snapshot> {
    let mut layout: toml::Table = toml::from_str(text).map_err(io::Error::other)?;
    let name = layout.remove("name").and_then(|value| match value {
        toml::Value::String(name) if !name.trim().is_empty() => Some(name),
        _ => None,
    });
    let pinned = layout.remove("pinned") == Some(toml::Value::Boolean(true));
    Ok(Snapshot {
        name,
        pinned,
        layout,
    })
}

/// The kept layouts, newest first.
pub(super) fn entries(directory: &Path) -> Result<Vec<Entry>, String> {
    let mut paths = snapshots(directory).map_err(|error| at(directory, error))?;
    paths.sort_unstable_by(|a, b| b.0.cmp(&a.0));
    Ok(paths
        .into_iter()
        .map(|(_, path)| Entry {
            timestamp: path
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into(),
            snapshot: fs::read_to_string(&path)
                .and_then(|text| snapshot(&text))
                .map_err(|error| at(&path, error)),
            path,
        })
        .collect())
}

/// Keeps `dock` unless it is kept already.
pub(super) fn save(directory: &Path, dock: &Dock) -> Result<(), String> {
    save_text(
        directory,
        &crate::history::local_timestamp(),
        &file::write(dock),
        None,
    )
    .map_err(|error| at(directory, error))
}

/// Keeps `dock` under `name`; when it is kept already, its oldest file gets the name.
pub(super) fn name_layout(directory: &Path, dock: &Dock, name: &str) -> Result<(), String> {
    save_text(
        directory,
        &crate::history::local_timestamp(),
        &file::write(dock),
        Some(name),
    )
    .map_err(|error| at(directory, error))
}

/// The oldest entry that keeps `dock`.
pub(super) fn original_entry<'a>(entries: &'a [Entry], dock: &Dock) -> Option<&'a Entry> {
    let snapshot = snapshot(&file::write(dock)).ok()?;
    entries.iter().rev().find(|entry| {
        entry
            .snapshot
            .as_ref()
            .is_ok_and(|saved| saved.layout == snapshot.layout)
    })
}

/// Names the entry; an empty name takes its name away.
pub(super) fn rename(directory: &Path, entry: &Entry, name: &str) -> Result<(), String> {
    let _lock = lock(directory).map_err(|error| at(directory, error))?;
    let current = fs::read_to_string(&entry.path).map_err(|error| at(&entry.path, error))?;
    replace_name(&entry.path, &current, name).map_err(|error| at(&entry.path, error))
}

pub(super) fn set_pinned(directory: &Path, entry: &Entry, pinned: bool) -> Result<(), String> {
    let _lock = lock(directory).map_err(|error| at(directory, error))?;
    let current = fs::read_to_string(&entry.path).map_err(|error| at(&entry.path, error))?;
    with_metadata(&current, "pinned", pinned.into(), !pinned)
        .and_then(|updated| replace(&entry.path, &current, &updated))
        .map_err(|error| at(&entry.path, error))
}

/// Waits until no other writer holds the directory.
fn lock(directory: &Path) -> io::Result<fs::File> {
    fs::create_dir_all(directory)?;
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(directory.join(".lock"))?;
    lock.lock()?;
    Ok(lock)
}

fn save_text(directory: &Path, stamp: &str, text: &str, name: Option<&str>) -> io::Result<()> {
    let content = snapshot(text)?.layout;
    let _lock = lock(directory)?;
    let mut paths = snapshots(directory)?;
    paths.sort_unstable_by(|a, b| a.0.cmp(&b.0));
    let mut sequence = 0;
    for ((existing_stamp, index), path) in paths {
        if existing_stamp == stamp {
            sequence = sequence.max(index);
        }
        let saved = fs::read_to_string(&path)?;
        if snapshot(&saved).is_ok_and(|saved| saved.layout == content) {
            if let Some(name) = name {
                replace_name(&path, &saved, name)?;
            }
            return Ok(());
        }
    }
    let next = sequence
        .checked_add(1)
        .ok_or_else(|| io::Error::other("layout history sequence overflow"))?;
    let path = directory.join(format!("{stamp}_{next:03}.toml"));
    let named;
    let text = if let Some(name) = name {
        named = with_name(text, name)?;
        &named
    } else {
        text
    };
    write(&path, text)
}

fn replace_name(path: &Path, text: &str, name: &str) -> io::Result<()> {
    let updated = with_name(text, name)?;
    replace(path, text, &updated)
}

fn replace(path: &Path, text: &str, updated: &str) -> io::Result<()> {
    if updated != text {
        write(path, updated)?;
    }
    Ok(())
}

/// Written whole or not at all; the `.lock` keeps two writers off the same name.
fn write(path: &Path, text: &str) -> io::Result<()> {
    crate::state_store::atomic_write(path, text.as_bytes()).map_err(io::Error::other)
}

fn with_name(text: &str, name: &str) -> io::Result<String> {
    with_metadata(text, "name", name.into(), name.is_empty())
}

/// `text` with the top-level `key` set to `value`, the rest of the text as it was; left out
/// when it is absent and `omit_if_absent`.
fn with_metadata(
    text: &str,
    key: &str,
    value: toml::Value,
    omit_if_absent: bool,
) -> io::Result<String> {
    let fields: std::collections::BTreeMap<String, toml::Spanned<toml::Value>> =
        toml::from_str(text).map_err(io::Error::other)?;
    if let Some(old) = fields.get(key) {
        if std::mem::discriminant(old.get_ref()) != std::mem::discriminant(&value) {
            return Err(io::Error::new(
                ErrorKind::InvalidData,
                format!("{key} must be a {}", value.type_str()),
            ));
        }
        if old.get_ref() == &value {
            return Ok(text.into());
        }
        let mut updated = text.to_owned();
        updated.replace_range(old.span(), &value.to_string());
        Ok(updated)
    } else if omit_if_absent {
        Ok(text.into())
    } else {
        Ok(format!("{key} = {value}\n{text}"))
    }
}

type SnapshotPath = ((String, u32), PathBuf);

fn snapshots(directory: &Path) -> io::Result<Vec<SnapshotPath>> {
    let entries = match fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(vec![]),
        Err(error) => return Err(error),
    };
    let mut paths = vec![];
    for entry in entries {
        let entry = entry?;
        let name = entry.file_name();
        let Some((stamp, index)) = name
            .to_str()
            .and_then(|name| name.strip_suffix(".toml"))
            .and_then(|name| name.rsplit_once('_'))
        else {
            continue;
        };
        let Ok(sequence) = index.parse() else {
            continue;
        };
        if stamp.len() == 19 && index == format!("{sequence:03}") && entry.file_type()?.is_file() {
            paths.push(((stamp.into(), sequence), entry.path()));
        }
    }
    Ok(paths)
}

fn at(path: &Path, error: io::Error) -> String {
    format!("{}: {error}", path.display())
}

#[cfg(test)]
mod tests;

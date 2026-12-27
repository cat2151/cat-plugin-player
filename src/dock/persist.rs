//! Keeps the layout equal to `layout-auto.toml`: written when it changed, at each poll and at
//! exit, and an edit of the file applied at the next poll. While the file does not read,
//! nothing is written, so its text stays until it is fixed. The layout an edit, a layout chosen
//! from the list or the exit replaces is kept in the history first.
use super::{Dock, file, history};
use eframe::egui;
use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

pub(crate) const NAME: &str = "layout-auto.toml";
const POLL: Duration = Duration::from_millis(500);

pub(super) struct LayoutFile {
    path: PathBuf,
    /// The file's text as last read or written.
    text: Option<String>,
    last: Instant,
    /// Why the file's text is not the layout; empty when it is.
    error: String,
    /// Why the layout an edit replaced was not kept in the history.
    history_error: Option<String>,
}

impl LayoutFile {
    /// Writes `dock` unless the file does not read.
    fn save(&mut self, dock: &Dock) {
        if !self.error.is_empty() {
            return;
        }
        let text = file::write(dock);
        if self.text.as_ref() != Some(&text) {
            match crate::state_store::atomic_write(&self.path, text.as_bytes()) {
                Ok(()) => self.text = Some(text),
                Err(error) => self.error = message(error),
            }
        }
    }

    fn history(&self) -> PathBuf {
        history::beside(&self.path)
    }

    /// Keeps `original` in the history, then writes `chosen`; neither when the file does not
    /// read, nor the file when it changed since it was last read or written.
    fn confirm(&mut self, original: &Dock, chosen: &Dock) -> Result<(), String> {
        if !self.error.is_empty() {
            return Err(self.error.clone());
        }
        history::save(&self.history(), original)?;
        match std::fs::read_to_string(&self.path) {
            Ok(current) if self.text.as_ref() != Some(&current) => {
                return Err(crate::i18n::t("layout_history_source_changed").into());
            }
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(format!("{}: {error}", self.path.display())),
        }
        let text = file::write(chosen);
        crate::state_store::atomic_write(&self.path, text.as_bytes())?;
        self.text = Some(text);
        self.history_error = None;
        Ok(())
    }

    /// The file's layout when its text changed since it was last read or written.
    fn read(&mut self) -> Option<Dock> {
        let text = match std::fs::read_to_string(&self.path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return None,
            Err(error) => {
                self.error = message(error.to_string());
                return None;
            }
        };
        if self.text.as_ref() == Some(&text) {
            return None;
        }
        let read = file::read(&text);
        self.text = Some(text);
        match read {
            Ok(dock) => {
                self.error.clear();
                Some(dock)
            }
            Err(error) => {
                self.error = message(error);
                None
            }
        }
    }
}

fn message(error: String) -> String {
    crate::i18n::render("dock_layout_error", &[("file", NAME), ("error", &error)])
}

impl Dock {
    /// Takes the layout kept in `dir`, the first one when it is absent or does not read, and
    /// keeps it there from now on.
    pub(crate) fn keep_layout_in(&mut self, dir: &Path) {
        let mut file = LayoutFile {
            path: dir.join(NAME),
            text: None,
            last: Instant::now(),
            error: String::new(),
            history_error: None,
        };
        if let Some(read) = file.read() {
            *self = read;
        }
        self.file = Some(file);
    }

    /// At exit: keeps the layout in the history and writes it; the one a list of layouts opened
    /// on while it is open. The file is written even when the history is not.
    pub(crate) fn save_layout(&mut self) -> Result<(), String> {
        if self.picker.active() {
            self.cancel_pick();
        }
        let Some(file) = self.file.take() else {
            return Ok(());
        };
        let kept = if file.error.is_empty() {
            history::save(&file.history(), self)
        } else {
            Ok(())
        };
        self.file = Some(file);
        self.write_layout();
        kept
    }

    /// Writes the layout unless the file does not read.
    fn write_layout(&mut self) {
        if let Some(mut file) = self.file.take() {
            file.save(self);
            self.file = Some(file);
        }
    }

    /// Keeps `original` in the history and writes the layout shown, chosen in place of it.
    pub(super) fn confirm_layout(&mut self, original: &Dock) -> Result<(), String> {
        let Some(mut file) = self.file.take() else {
            return Ok(());
        };
        let confirmed = file.confirm(original, self);
        self.file = Some(file);
        confirmed
    }

    /// Why the file's text is not the layout.
    pub(super) fn layout_error(&self) -> Option<&str> {
        let error = &self.file.as_ref()?.error;
        (!error.is_empty()).then_some(error.as_str())
    }

    /// The directory of the layouts kept beside the file.
    pub(super) fn layout_history(&self) -> Option<PathBuf> {
        self.file.as_ref().map(LayoutFile::history)
    }

    /// Why the layout an edit of the file replaced is not in the history.
    pub(super) fn history_error(&self) -> Option<&str> {
        self.file.as_ref()?.history_error.as_deref()
    }

    /// Lets the next frame poll without waiting.
    #[cfg(test)]
    pub(super) fn poll_now(&mut self) {
        if let Some(file) = &mut self.file {
            file.last = Instant::now().checked_sub(POLL).unwrap_or(file.last);
        }
    }

    /// The text the file gets.
    #[cfg(test)]
    pub(super) fn text(&self) -> String {
        file::write(self)
    }
}

/// Applies an edit of the file and writes what changed, once a `POLL`; the window draws again
/// by then without input, so an edit is applied while it is idle. Not while a list of layouts
/// shows its rows' layouts.
pub(super) fn follow(ctx: &egui::Context, dock: &mut Dock) {
    if dock.picker.active() {
        return;
    }
    let Some(mut file) = dock.file.take() else {
        return;
    };
    let elapsed = file.last.elapsed();
    if elapsed < POLL {
        ctx.request_repaint_after(POLL - elapsed);
        dock.file = Some(file);
        return;
    }
    file.last = Instant::now();
    ctx.request_repaint_after(POLL);
    if let Some(read) = file.read() {
        // Drawn now, not at the next poll: the frame that read it has drawn the old layout.
        ctx.request_repaint();
        // The edit is applied even when the layout it replaces is not kept.
        file.history_error = history::save(&file.history(), dock).err();
        *dock = read;
    }
    dock.file = Some(file);
    dock.write_layout();
}

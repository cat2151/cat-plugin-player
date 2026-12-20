//! Keeps the layout equal to `layout-auto.toml`: written when it changed, at each poll and at
//! exit, and an edit of the file applied at the next poll. While the file does not read,
//! nothing is written, so its text stays until it is fixed.
use super::{Dock, file};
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
    format!("{NAME}: {error}. The layout is unchanged.")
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
        };
        if let Some(read) = file.read() {
            *self = read;
        }
        self.file = Some(file);
    }

    /// Writes the layout, at exit.
    pub(crate) fn save_layout(&mut self) {
        if let Some(mut file) = self.file.take() {
            file.save(self);
            self.file = Some(file);
        }
    }

    /// Why the file's text is not the layout.
    pub(super) fn layout_error(&self) -> Option<&str> {
        let error = &self.file.as_ref()?.error;
        (!error.is_empty()).then_some(error.as_str())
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
/// by then without input, so an edit is applied while it is idle.
pub(super) fn follow(ctx: &egui::Context, dock: &mut Dock) {
    let Some(file) = dock.file.as_mut() else {
        return;
    };
    let elapsed = file.last.elapsed();
    if elapsed < POLL {
        ctx.request_repaint_after(POLL - elapsed);
        return;
    }
    file.last = Instant::now();
    ctx.request_repaint_after(POLL);
    if let Some(read) = file.read() {
        // Drawn now, not at the next poll: the frame that read it has drawn the old layout.
        ctx.request_repaint();
        let file = dock.file.take();
        *dock = read;
        dock.file = file;
    }
    dock.save_layout();
}

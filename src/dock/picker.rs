//! The list a layout is chosen from, in an OS window of its own: the layout it opened on, then
//! either the presets, or the first layout and the kept layouts, the pinned ones first and each
//! group newest first. ↑↓ shows the row's layout in the main window at once, Enter keeps it, Esc
//! or closing the window puts back the one the list opened on; F2 names the row's kept layout.
//! While it is open, `layout-auto.toml` is neither written nor read.
use super::{Dock, file, history, owner};
use crate::i18n::t;
use eframe::egui;
use std::path::Path;

pub(super) mod preset;
mod view;

const ORIGINAL_ROW: usize = 0;
const INITIAL_ROW: usize = 1;
/// The row of the first kept layout.
const FIRST_KEPT: usize = INITIAL_ROW + 1;

#[derive(Default)]
pub(super) struct Picker(Option<Session>);

struct Session {
    /// The layout the list opened on, while another row's is shown.
    original: Option<Box<Dock>>,
    /// The list shows these instead of the history; `entries` is then empty.
    presets: Option<Vec<preset::Preset>>,
    /// The kept layouts in the order of their rows.
    entries: Vec<history::Entry>,
    /// The kept layout that is the one the list opened on.
    original_timestamp: Option<String>,
    selected: usize,
    /// The selected row's layout is the one shown.
    preview_valid: bool,
    /// Why the row selected is not shown or not kept.
    error: Option<String>,
    name_edit: Option<NameEdit>,
    /// The main window owns the list's native window.
    owned: bool,
}

struct NameEdit {
    draft: String,
    /// The kept layout named, when it is kept.
    timestamp: Option<String>,
    focus: bool,
}

enum Action {
    Browse(Input),
    TogglePin(usize),
    EditName,
    SaveName,
    CancelName,
    Close,
    None,
}

struct Input {
    selected: usize,
    confirm: bool,
    cancel: bool,
}

impl Picker {
    pub(super) fn active(&self) -> bool {
        self.0.is_some()
    }

    fn act(&mut self, action: Action, dock: &mut Dock) {
        let input = match action {
            Action::Browse(input) => input,
            Action::Close => return self.cancel(dock),
            Action::None => return,
            action => {
                if let Some(session) = &mut self.0 {
                    session.edit(action, dock);
                }
                return;
            }
        };
        if input.cancel {
            return self.cancel(dock);
        }
        let Some(session) = &mut self.0 else {
            return;
        };
        if input.selected != session.selected {
            session.preview(input.selected, dock);
        }
        if !input.confirm || !session.preview_valid {
            return;
        }
        let confirmed = match &session.original {
            // The row of the layout it opened on: nothing to write.
            None => Ok(()),
            Some(original) => dock.confirm_layout(original),
        };
        match confirmed {
            Ok(()) => self.0 = None,
            Err(error) => session.error = Some(error),
        }
    }

    fn cancel(&mut self, dock: &mut Dock) {
        if let Some(original) = self.0.take().and_then(|session| session.original) {
            swap(dock, *original);
        }
    }
}

impl Session {
    fn new(presets: Option<Vec<preset::Preset>>) -> Self {
        Self {
            original: None,
            presets,
            entries: vec![],
            original_timestamp: None,
            selected: ORIGINAL_ROW,
            preview_valid: true,
            error: None,
            name_edit: None,
            owned: false,
        }
    }

    fn last_row(&self) -> usize {
        match &self.presets {
            Some(presets) => ORIGINAL_ROW + presets.len(),
            None => INITIAL_ROW + self.entries.len(),
        }
    }

    fn title_key(&self) -> &'static str {
        if self.presets.is_some() {
            "layout_preset_title"
        } else {
            "layout_history_title"
        }
    }

    fn original_entry(&self) -> Option<&history::Entry> {
        let timestamp = self.original_timestamp.as_deref()?;
        (self.entries.iter()).find(|entry| entry.timestamp == timestamp)
    }

    fn original_name(&self) -> Option<&str> {
        self.original_entry()?.name()
    }

    fn selected_entry(&self) -> Option<&history::Entry> {
        match self.selected.checked_sub(FIRST_KEPT) {
            Some(index) => self.entries.get(index),
            None if self.selected == ORIGINAL_ROW => self.original_entry(),
            None => None,
        }
    }

    fn selected_name(&self) -> Option<&str> {
        self.selected_entry()?.name()
    }

    /// Whether the selected row's layout can be named: in the history, the one it opened on, or
    /// a kept one that reads.
    fn can_name(&self) -> bool {
        self.presets.is_none()
            && (self.selected == ORIGINAL_ROW
                || (self.selected_entry()).is_some_and(|entry| entry.snapshot.is_ok()))
    }

    fn preview(&mut self, row: usize, dock: &mut Dock) {
        self.selected = row;
        self.error = None;
        self.preview_valid = true;
        if row == ORIGINAL_ROW {
            if let Some(original) = self.original.take() {
                swap(dock, *original);
            }
            return;
        }
        let next = match (&self.presets, row.checked_sub(FIRST_KEPT)) {
            (Some(presets), _) => presets[row - ORIGINAL_ROW - 1].read(),
            (None, None) => Ok(Dock::default()),
            (None, Some(index)) => read(&self.entries[index]),
        };
        match next {
            Ok(next) => {
                let shown = swap(dock, next);
                // A row shown after another leaves the original kept.
                self.original.get_or_insert(Box::new(shown));
            }
            Err(error) => {
                self.preview_valid = false;
                self.error = Some(error);
            }
        }
    }

    /// Lists `entries`; `dock` is the layout shown.
    fn set_entries(&mut self, mut entries: Vec<history::Entry>, dock: &Dock) {
        let original = self.original.as_deref().unwrap_or(dock);
        self.original_timestamp =
            history::original_entry(&entries, original).map(|entry| entry.timestamp.clone());
        // Stable: newest first within each group.
        entries.sort_by_key(|entry| !entry.pinned());
        self.entries = entries;
    }

    /// Reads the kept layouts again, keeping the kept layout selected; the layout it opened on
    /// when that one is gone.
    fn reload(&mut self, dock: &mut Dock, directory: &Path) -> Result<(), String> {
        let entries = history::entries(directory)?;
        let selected = (self.selected.checked_sub(FIRST_KEPT))
            .map(|index| self.entries[index].timestamp.clone());
        self.set_entries(entries, dock);
        if let Some(timestamp) = selected {
            match (self.entries.iter()).position(|entry| entry.timestamp == timestamp) {
                Some(index) => self.selected = index + FIRST_KEPT,
                None => self.preview(ORIGINAL_ROW, dock),
            }
        }
        Ok(())
    }

    /// Naming and pinning.
    fn edit(&mut self, action: Action, dock: &mut Dock) {
        match action {
            Action::EditName => {
                self.name_edit = Some(NameEdit {
                    draft: self.selected_name().unwrap_or_default().to_owned(),
                    timestamp: self.selected_entry().map(|entry| entry.timestamp.clone()),
                    focus: true,
                });
                self.error = None;
            }
            Action::SaveName => self.save_name(dock),
            Action::CancelName => {
                self.name_edit = None;
                self.error = None;
            }
            Action::TogglePin(index) => self.toggle_pin(index, dock),
            Action::Browse(_) | Action::Close | Action::None => {}
        }
    }

    fn save_name(&mut self, dock: &mut Dock) {
        let Some(edit) = &self.name_edit else { return };
        let name = edit.draft.trim().to_owned();
        if name == self.selected_name().unwrap_or_default() {
            self.name_edit = None;
            return;
        }
        let Some(directory) = dock.layout_history() else {
            return;
        };
        let named = match self.selected.checked_sub(FIRST_KEPT) {
            Some(index) => history::rename(&directory, &self.entries[index], &name),
            None => {
                let original = self.original.as_deref().unwrap_or(dock);
                history::name_layout(&directory, original, &name)
            }
        };
        match named.and_then(|()| self.reload(dock, &directory)) {
            Ok(()) => {
                self.name_edit = None;
                self.error = None;
            }
            Err(error) => self.error = Some(error),
        }
    }

    fn toggle_pin(&mut self, index: usize, dock: &mut Dock) {
        let Some(directory) = dock.layout_history() else {
            return;
        };
        let entry = &self.entries[index];
        let pinned = history::set_pinned(&directory, entry, !entry.pinned());
        match pinned.and_then(|()| self.reload(dock, &directory)) {
            Ok(()) if self.preview_valid => self.error = None,
            Ok(()) => {}
            Err(error) => self.error = Some(error),
        }
    }
}

/// The kept layout of `entry`.
fn read(entry: &history::Entry) -> Result<Dock, String> {
    let snapshot = entry.snapshot.as_ref().map_err(Clone::clone)?;
    toml::to_string(&snapshot.layout)
        .map_err(|error| error.to_string())
        .and_then(|text| file::read(&text))
        .map_err(|error| format!("{}: {error}", entry.timestamp))
}

/// Shows `next` in the main window; the file stays with the layout shown. Returns the layout
/// it replaced.
fn swap(dock: &mut Dock, mut next: Dock) -> Dock {
    next.file = dock.file.take();
    next.reopened();
    std::mem::replace(dock, next)
}

impl Dock {
    /// Whether the list can open: the layout is kept in a file that reads, and it is closed.
    pub(crate) fn can_pick_layout(&self) -> bool {
        self.file.is_some() && self.layout_error().is_none() && !self.picker.active()
    }

    /// Opens `list` at the next frame; from ☰, drawn while the tree is out.
    pub(crate) fn ask_pick_layout(&mut self, list: super::LayoutList) {
        self.pick_asked = Some(list);
    }

    /// Opens the list on the layout shown. A history that does not read lists no kept layout
    /// and tells why.
    pub(crate) fn pick_layout(&mut self) {
        if !self.can_pick_layout() {
            return;
        }
        let mut session = Session::new(None);
        match self
            .layout_history()
            .map(|directory| history::entries(&directory))
        {
            Some(Ok(entries)) => session.set_entries(entries, self),
            Some(Err(error)) => session.error = Some(error),
            None => {}
        }
        self.picker.0 = Some(session);
    }

    /// Opens the list of the presets of `layout-presets.toml`, read again each time. A file
    /// that does not read lists no preset and tells why.
    pub(super) fn pick_presets(&mut self) {
        match preset::load() {
            Ok(presets) => self.pick_preset(presets),
            Err(error) => {
                self.pick_preset(vec![]);
                if let Some(session) = &mut self.picker.0 {
                    session.error = Some(error);
                }
            }
        }
    }

    /// Opens the list of `presets` on the layout shown.
    pub(super) fn pick_preset(&mut self, presets: Vec<preset::Preset>) {
        if self.can_pick_layout() {
            self.picker.0 = Some(Session::new(Some(presets)));
        }
    }

    /// Puts back the layout the list opened on, and closes it.
    pub(super) fn cancel_pick(&mut self) {
        let mut picker = std::mem::take(&mut self.picker);
        picker.cancel(self);
    }
}

/// Draws the open list and applies its keys, before the panes are drawn.
pub(super) fn show(ctx: &egui::Context, dock: &mut Dock) {
    let mut picker = std::mem::take(&mut dock.picker);
    let Some(session) = &mut picker.0 else {
        // Closed: nothing was taken.
        return;
    };
    let key = session.title_key();
    let title = t(key);
    let viewport = egui::ViewportId::from_hash_of(("cat-plugin-player", key));
    let builder = egui::ViewportBuilder::default()
        .with_title(title)
        .with_inner_size([350.0, 360.0]);
    let (native, action) = ctx.show_viewport_immediate(viewport, builder, |ui, class| {
        if class == egui::ViewportClass::EmbeddedWindow {
            let modal = egui::Modal::new(viewport.0).show(ui.ctx(), |ui| session.list(ui));
            (false, modal.inner)
        } else {
            let panel = egui::CentralPanel::default().show(ui, |ui| session.list(ui));
            (true, panel.inner)
        }
    });
    if native && !session.owned {
        let main = ctx
            .input(|i| i.viewport().title.clone())
            .unwrap_or_default();
        session.owned = owner::adopt(&main, title);
    }
    picker.act(action, dock);
    dock.picker = picker;
}

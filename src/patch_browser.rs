//! Browser state and integration with the existing main-thread patch transaction.
use crate::patch_browser_catalog::{Listing, Snapshot};
use crate::patch_filter_store::Store;
use crate::status::{BrowserFilter, PatchIdentity};
use crate::status_line::StatusLine;
use crate::{App, patch_browser_requests::Requests, patch_preparation::Preparation};
use crate::{patch_browser_ui::RowTint, patch_catalog::Candidate};
use cmrt_patch_select::FilterGroup;
use std::sync::mpsc::Receiver;

pub(crate) type SnapshotResult = Result<(Snapshot, Option<Store>), String>;

#[derive(Default)]
pub(crate) struct Browser {
    pub open: bool,
    pub window_position: Option<eframe::egui::Pos2>,
    pub requests: Requests,
    pub preparation: Preparation,
    pub snapshot: Option<Snapshot>,
    pub store: Option<Store>,
    pub build: Option<Receiver<SnapshotResult>>,
    pub generation: u64,
    pub build_generation: u64,
    pub role: usize,
    pub preset: usize,
    pub query: String,
    pub initial_filter_fallback: Option<(String, String)>,
    pub solo_draft: Option<String>,
    pub condition_menu: bool,
    pub results: Vec<usize>,
    pub listing: Listing,
    pub row_labels: Vec<String>,
    pub row_tints: Vec<RowTint>,
    /// Saved preset label, resolved once the first snapshot names the presets again.
    pub restore_preset: Option<String>,
    /// Saved playing patch, resolved once the first snapshot lists candidates again.
    pub restore_playing: Option<PatchIdentity>,
    /// Named cursor waiting for the catalog; independent of the playing patch.
    pub restore_selected: Option<PatchIdentity>,
    pub selected: Option<usize>,
    pub error: Option<String>,
    pub build_error: Option<String>,
    pub scroll_to_selected: bool,
    /// `[` / `]` moved the Type pane's choice out of the painted rows.
    pub scroll_to_preset: bool,
    /// Set on open; reveal the saved named cursor, or the playing patch, after loading.
    pub reveal_pending: bool,
    pub reveal_node: Option<crate::resident_ipc::NodeBrowser>,
    /// Role to draw from once a resident browser has a filtered catalog.
    pub random_on_open: Option<usize>,
    /// The resident role workflow can advance only after its current patch applies.
    pub confirm_on_enter: bool,
    /// One-shot closing reason for the resident notification.
    pub confirmed: bool,
    pub list_columns: usize,
    /// `w`: columns as wide as the longest label instead of the fixed width.
    pub fit_columns: bool,
    /// Cached for `fit_columns`; cleared whenever the labels change.
    pub widest_label: Option<f32>,
    /// Hovered cell and when the pointer came to rest on it, for its tooltip.
    pub hover_since: Option<(usize, f64)>,
    /// Vim-style count typed before a movement key.
    pub count: Option<usize>,
    /// Save the currently loaded instrument on the root UI thread.
    pub favorite_requested: bool,
    pub main_random: MainRandom,
    pub main_random_overlay: bool,
    pub main_random_paint_pass: u64,
}

impl Browser {
    pub fn restored(filter: BrowserFilter) -> Self {
        Self {
            role: FilterGroup::ALL
                .iter()
                .position(|group| group.label() == filter.role)
                .unwrap_or_default(),
            restore_preset: Some(filter.preset),
            restore_playing: filter.playing,
            restore_selected: filter.selected,
            query: filter.query,
            fit_columns: filter.fit_columns,
            ..Default::default()
        }
    }

    pub fn saved_filter(&self) -> BrowserFilter {
        let preset = self.restore_preset.clone().or_else(|| {
            let presets = &self.snapshot.as_ref()?.presets[self.role];
            Some(presets.get(self.preset)?.label.clone())
        });
        BrowserFilter {
            role: FilterGroup::ALL[self.role].label().into(),
            preset: preset.unwrap_or_default(),
            query: self.query.clone(),
            fit_columns: self.fit_columns,
            selected: self.saved_cursor(),
            playing: self
                .requests
                .applied
                .as_ref()
                .map(identity)
                .or_else(|| self.restore_playing.clone()),
        }
    }

    /// A patch applied since startup wins over the saved one.
    pub fn resolve_restored_playing(&mut self) {
        let Some(snapshot) = &self.snapshot else {
            return;
        };
        let Some(saved) = self.restore_playing.take() else {
            return;
        };
        if self.requests.applied.is_none() {
            self.requests.applied = snapshot
                .candidates
                .iter()
                .find(|candidate| identity(candidate) == saved)
                .cloned();
        }
    }

    /// Unknown labels (a deleted user preset) fall back to the role's ALL.
    pub fn resolve_restored_preset(&mut self) {
        let (Some(label), Some(snapshot)) = (&self.restore_preset, &self.snapshot) else {
            return;
        };
        self.preset = snapshot.presets[self.role]
            .iter()
            .position(|preset| preset.label == *label)
            .unwrap_or_default();
        self.restore_preset = None;
    }

    pub fn open_window(&mut self) {
        self.restore_selected = self.saved_cursor();
        self.open = true;
        self.confirmed = false;
        self.reveal_pending = true;
    }

    /// Keep the named cursor across closing without queuing another sound.
    pub fn close(&mut self) {
        self.open = false;
        self.window_position = None;
        self.solo_draft = None;
        self.condition_menu = false;
        self.count = None;
        self.random_on_open = None;
        self.reveal_node = None;
        self.requests.invalidate();
    }

    /// Restore only the cursor, preferring its saved name over the playing patch.
    pub fn reveal_playing(&mut self) {
        if let Some(node) = self.reveal_node.take() {
            self.reveal_node_patch(&node);
            return;
        }
        if self.reveal_saved_cursor() {
            return;
        }
        let (Some(snapshot), Some(playing)) = (&self.snapshot, &self.requests.applied) else {
            self.scroll_to_selected = true;
            return;
        };
        let playing = identity(playing);
        if let Some(index) = self
            .results
            .iter()
            .copied()
            .find(|&index| identity(&snapshot.candidates[index]) == playing)
        {
            self.selected = Some(index);
        }
        self.scroll_to_selected = true;
    }

    pub fn select(&mut self, index: usize) {
        if self.error.is_some() {
            return;
        }
        if let Some(candidate) = self
            .snapshot
            .as_ref()
            .and_then(|snapshot| snapshot.candidates.get(index))
        {
            self.restore_selected = None;
            self.selected = Some(index);
            self.requests.select(candidate.clone(), self.generation);
            self.scroll_to_selected = true;
        }
    }

    pub fn filter(&mut self, changed: bool) {
        let Some(snapshot) = &self.snapshot else {
            return;
        };
        if let Some((initial, fallback)) = self.initial_filter_fallback.take()
            && self.query == initial
            && snapshot.filter(0, 0, &initial).is_ok_and(|r| r.is_empty())
        {
            self.query = fallback;
        }
        self.listing = snapshot.listing(&self.query);
        // A restored or Solo / Mute narrowed role or preset may be hidden; fall back to a listed one.
        if !self.listing.role(self.role) {
            self.role = 0;
            self.preset = 0;
        }
        self.preset = self.preset.min(snapshot.presets[self.role].len() - 1);
        if !self.listing.preset(self.role, self.preset) {
            self.preset = 0;
        }
        match snapshot.filter(self.role, self.preset, &self.query) {
            Ok(results) => {
                self.error = None;
                self.results = results;
                self.refresh_row_labels();
                if changed {
                    self.scroll_to_selected = true;
                }
                if changed
                    && !self
                        .selected
                        .is_some_and(|index| self.results.contains(&index))
                {
                    self.requests.invalidate();
                    self.selected = None;
                    // The cursor may be absent after a rescan, reopening, or an
                    // invalid/empty query. Prefer the sound already in use before
                    // requesting the first result; bundle relocation is harmless.
                    let playing = self.requests.applied.as_ref().map(identity);
                    let retained = playing.and_then(|playing| {
                        self.results.iter().copied().find(|&index| {
                            identity(&self.snapshot.as_ref().unwrap().candidates[index]) == playing
                        })
                    });
                    if let Some(index) = retained {
                        self.selected = Some(index);
                    } else if let Some(&first) = self.results.first() {
                        self.select(first);
                    }
                }
            }
            Err(error) => {
                self.error = Some(error);
                self.results.clear();
                self.row_labels.clear();
                self.row_tints.clear();
                self.widest_label = None;
                self.selected = None;
                self.requests.invalidate();
            }
        }
    }
}

/// A rescan may change the bundle path of the same patch, so it is not part of identity.
fn identity(candidate: &Candidate) -> PatchIdentity {
    PatchIdentity {
        format: candidate.format.clone(),
        plugin_id: candidate.plugin_id.clone(),
        path: candidate.path.clone(),
        display: candidate.display.clone(),
    }
}

impl App {
    pub(crate) fn invalidate_browser_live(&mut self) {
        self.patch_browser.requests.invalidate();
        self.patch_browser.requests.applied = None;
        self.patch_browser.restore_playing = None;
        self.patch_browser.restore_selected = None;
        self.patch_browser.selected = None;
    }
    pub(crate) fn poll_browser_patch(&mut self, ctx: &eframe::egui::Context) {
        if let Some(result) = self.patch_browser.preparation.poll() {
            match result {
                Ok(prepared) => {
                    // External live changes invalidate requests. Own preparation has now drained.
                    if self.scanning
                        || self.deferred_scan
                        || self.restoring
                        || self.pending.is_some()
                        || self.effect_preparation.busy()
                    {
                        self.patch_browser.requests.invalidate();
                    }
                    if self.patch_browser.requests.ready().is_some() {
                        if self.resident_kit() && !self.live_resident_kit() {
                            self.drum_browser.prepared = Some(prepared.clone());
                            self.apply_patch(prepared);
                        } else if self.resident.is_some() {
                            self.offer_patch(prepared);
                        } else {
                            self.apply_patch(prepared);
                        }
                    }
                }
                Err(error) => {
                    let candidate = self
                        .patch_browser
                        .requests
                        .preparing
                        .as_ref()
                        .map(|ticket| ticket.candidate.clone());
                    if self.patch_browser.requests.failed_preparation() {
                        self.drum_patch_finished(false);
                        let target = candidate.map_or(String::new(), |candidate| {
                            format!(
                                "{} — {} ({}): ",
                                candidate.plugin_name,
                                candidate.display,
                                candidate.path.display()
                            )
                        });
                        self.status = StatusLine::new(
                            "status_patch_failed",
                            &[("error", &format!("{target}{error}"))],
                        );
                    }
                }
            }
        }
        let main_random = self.patch_browser.main_random == MainRandom::Start;
        if !(self.patch_browser.open || self.drum_browser.open || main_random)
            || self.patch_browser.main_random_waiting_for_paint(ctx)
            || self.actions_busy()
            || self.resident_waiting()
        {
            return;
        }
        if let Some(mut ticket) = self.patch_browser.requests.next() {
            self.patch_browser.main_random = MainRandom::Idle;
            let installed = self.plugins.iter().find(|plugin| {
                plugin.format == ticket.candidate.format
                    && plugin.id == ticket.candidate.plugin_id
                    && plugin.kind == crate::plugin_list::PluginKind::Instrument
            });
            let Some(installed) = installed else {
                self.patch_browser.requests.failed_preparation();
                self.drum_patch_finished(false);
                self.status = StatusLine::new("status_patch_plugin_gone", &[]);
                return;
            };
            ticket.candidate.bundle_path = installed.bundle_path.clone().into();
            self.status = StatusLine::new(
                "status_patch_preparing",
                &[
                    ("plugin", &ticket.candidate.plugin_name),
                    ("patch", &ticket.candidate.display),
                ],
            );
            self.remember_preparation_target();
            self.patch_browser.preparation.start(ticket.candidate, ctx);
        }
    }
}

#[path = "patch_browser_cursor.rs"]
mod cursor;
#[path = "patch_browser_main_random.rs"]
mod main_random;
pub(crate) use main_random::MainRandom;

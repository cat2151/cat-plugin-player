//! One-shot, audio-first catalog loading. No native host crosses the worker boundary.
use crate::ffi::PluginInfo;
use crate::status_line::StatusLine;
use eframe::egui;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};

pub(crate) const SURGE_ID: &str = "org.surge-synth-team.surge-xt";

pub(crate) fn busy(scanning: bool, restoring: bool, generating: bool, preparing: bool) -> bool {
    scanning || restoring || generating || preparing
}

#[derive(Clone, Debug)]
pub(crate) struct Candidate {
    pub format: String,
    pub plugin_id: String,
    pub plugin_name: String,
    pub display: String,
    pub path: PathBuf,
    pub bundle_path: PathBuf,
    pub entry: cmrt_patch_select::PatchCatalogEntry,
    pub measurement: cmrt_tui_core::patch_load::PatchLoadMeasurement,
}

type LoadResult = Result<Vec<Candidate>, String>;

#[derive(Default)]
enum State {
    #[default]
    NotStarted,
    Loading(Receiver<LoadResult>),
    Ready(Vec<Candidate>),
    Unavailable(String),
}

#[derive(Default)]
pub(crate) struct Catalog {
    state: State,
    eligible: Vec<usize>,
    pub generation: u64,
}

impl Catalog {
    pub(crate) fn loading(&self) -> bool {
        matches!(self.state, State::Loading(_))
    }

    pub(crate) fn replace(&mut self, candidates: Vec<Candidate>, plugins: &[PluginInfo]) {
        self.state = State::Ready(candidates);
        self.reconcile(plugins);
    }

    #[cfg(test)]
    pub(crate) fn from_candidates(candidates: Vec<Candidate>, plugins: &[PluginInfo]) -> Self {
        let mut catalog = Self {
            state: State::Ready(candidates),
            eligible: Vec::new(),
            generation: 0,
        };
        catalog.reconcile(plugins);
        catalog
    }
    pub fn update(&mut self, rendered: bool, ctx: &egui::Context) -> Option<StatusLine> {
        self.update_with(rendered, load_after_portable, {
            let ctx = ctx.clone();
            move || ctx.request_repaint()
        })
    }

    fn update_with(
        &mut self,
        rendered: bool,
        loader: impl FnOnce() -> LoadResult + Send + 'static,
        repaint: impl FnOnce() + Send + 'static,
    ) -> Option<StatusLine> {
        if rendered && matches!(self.state, State::NotStarted) {
            let (tx, rx) = mpsc::channel();
            self.state = State::Loading(rx);
            std::thread::spawn(move || {
                let _ = tx.send(loader());
                repaint();
            });
        }
        let State::Loading(rx) = &self.state else {
            return None;
        };
        let result = match rx.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => Err("catalog worker disconnected".into()),
        };
        match result {
            Ok(candidates) => {
                self.state = State::Ready(candidates);
                Some(StatusLine::default())
            }
            Err(error) => {
                self.state = State::Unavailable(error.clone());
                Some(StatusLine::new(
                    "status_patch_catalog_unavailable",
                    &[("error", &error)],
                ))
            }
        }
    }

    /// Call when the scan list changes, and when a worker result arrives.
    pub fn reconcile(&mut self, plugins: &[PluginInfo]) {
        self.generation += 1;
        self.eligible.clear();
        if let State::Ready(candidates) = &self.state {
            self.eligible.extend(
                candidates
                    .iter()
                    .enumerate()
                    .filter_map(|(index, candidate)| {
                        plugins
                            .iter()
                            .any(|plugin| {
                                plugin.format == candidate.format
                                    && plugin.id == candidate.plugin_id
                                    && plugin.kind == crate::plugin_list::PluginKind::Instrument
                            })
                            .then_some(index)
                    }),
            );
        }
    }

    pub fn candidates(&self) -> impl Iterator<Item = &Candidate> {
        let candidates = match &self.state {
            State::Ready(candidates) => candidates.as_slice(),
            _ => &[],
        };
        self.eligible.iter().map(move |&index| &candidates[index])
    }

    /// Keep missing instruments visible in the drum screen with an unavailable state.
    pub fn drum_candidates(&self) -> impl Iterator<Item = &Candidate> {
        let candidates = match &self.state {
            State::Ready(candidates) => candidates.as_slice(),
            _ => &[],
        };
        candidates.iter().filter(|c| c.measurement.drum_kit)
    }

    pub fn drum_notice(&self) -> Option<&str> {
        if let Some(notice) = self.notice() {
            return Some(notice);
        }
        if !cmrt_tui_core::patch_catalog_cache::cache_file_path().is_some_and(|p| p.exists()) {
            return Some(crate::i18n::t("drum_catalog_missing"));
        }
        None
    }

    pub fn notice(&self) -> Option<&str> {
        match &self.state {
            State::NotStarted => Some(crate::i18n::t("patch_catalog_waiting")),
            State::Loading(_) => Some(crate::i18n::t("patch_catalog_loading")),
            State::Unavailable(error) => Some(error),
            State::Ready(_) => None,
        }
    }
}

/// cmrt's own cache when it exists; otherwise the Surge XT catalog (ADR 0025).
fn loaded() -> Result<cmrt_tui_core::patch_catalog_cache::LoadedPatchCatalogCache, String> {
    use cmrt_tui_core::patch_catalog_cache;
    let cmrt_cache_exists = !cfg!(feature = "recording-mode")
        && patch_catalog_cache::cache_file_path().is_some_and(|path| path.exists());
    let loaded = if cmrt_cache_exists {
        patch_catalog_cache::load()
    } else {
        patch_catalog_cache::load_from(&crate::surge_patch_catalog::path()?)
    };
    loaded.map_err(|error| format!("{error:#}"))
}

/// The worker's load: cmrt's cache is first built from its portable/ files when absent
/// (fetched from cat-music-patterns if needed), so the Surge XT catalog is only the fallback.
fn load_after_portable() -> LoadResult {
    if !cfg!(feature = "recording-mode") {
        prepare_from_portable();
    }
    load()
}

fn prepare_from_portable() {
    use cmrt_catalog_portable as portable;
    match portable::prepare_with_cmrt_config() {
        Ok(portable::Prepared::Existing) => {}
        Ok(portable::Prepared::Converted(summary)) => {
            eprintln!("{}", summary.log_line());
            for error in &summary.conversion.version_errors {
                eprintln!("Patch catalog from portable/: version unavailable: {error}");
            }
        }
        Err(error) => eprintln!("Patch catalog from portable/ failed: {error:#}"),
    }
}

pub(crate) fn load() -> LoadResult {
    let mut candidates = candidates(loaded()?)?;
    crate::plugin_specific::apply_measured_patch_categories(&mut candidates);
    Ok(candidates)
}

/// The directories each plugin's candidate paths are built from, by plugin ID.
pub(crate) fn roots() -> Result<Vec<(String, Vec<String>)>, String> {
    let (snapshot, _) = loaded()?.into_parts();
    Ok(snapshot
        .patch_plugins()
        .plugins()
        .iter()
        .filter_map(|plugin| {
            let roots = match &plugin.base {
                cmrt_core::PatchBase::Shared(base) => vec![base.clone()],
                cmrt_core::PatchBase::PerRoot(roots) => {
                    roots.iter().map(|root| root.dir.clone()).collect()
                }
                cmrt_core::PatchBase::None => plugin.dirs.clone(),
            };
            Some((plugin.plugin_id.clone()?, roots))
        })
        .collect())
}

pub(crate) fn candidates(
    loaded: cmrt_tui_core::patch_catalog_cache::LoadedPatchCatalogCache,
) -> LoadResult {
    let (snapshot, _) = loaded.into_parts();
    let mut candidates = Vec::new();
    for (index, patch) in snapshot.audio_patches().iter().enumerate() {
        let plugin = snapshot
            .patch_plugins()
            .audio_info_for_ref(&patch.reference)
            .map_err(|error| error.to_string())?;
        let Some(id) = plugin.plugin_id.as_deref() else {
            continue;
        };
        if !cmrt_patches::supports_catalog_clap_plugin(id)
            || !std::path::Path::new(&plugin.plugin_path)
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("clap"))
        {
            continue;
        }
        let entry = cmrt_patch_select::PatchCatalogEntry::new(
            patch.reference.display.clone(),
            patch.normalized_display.clone(),
            plugin.name.clone(),
            patch.selector_category.clone(),
        )
        .with_merged(
            patch.merged.as_ref().map_or(1, |merged| merged.count),
            patch
                .merged
                .as_ref()
                .map_or_else(Vec::new, |merged| merged.names.clone()),
        );
        candidates.push(Candidate {
            format: "CLAP".into(),
            plugin_id: id.into(),
            plugin_name: plugin.name.clone(),
            display: patch.reference.display.clone(),
            path: plugin
                .patch_base
                .resolve(cmrt_core::split_display(&patch.reference.display).0)
                .into(),
            bundle_path: plugin.plugin_path.clone().into(),
            entry: match snapshot.known_mono().get(&index) {
                Some(unmarked_category) => entry.with_known_mono(unmarked_category.clone()),
                None => entry,
            },
            measurement: snapshot
                .load_measurements()
                .get(&patch.reference.display)
                .cloned()
                .unwrap_or_default(),
        });
    }
    Ok(candidates)
}

#[cfg(test)]
mod tests;

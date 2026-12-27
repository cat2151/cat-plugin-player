//! An immutable selector snapshot; indices never cross snapshot generations.
use crate::patch_catalog::Candidate;
use cmrt_patch_select::{
    FilterGroup, FilterPreset, PatchCatalogEntry, PreparedPresets, filter_candidates,
    plugin_menu::PluginMenu, preset_rank, sort_for_selector,
};
use cmrt_patches::{PatchRoleIndex, PatchRoleInput, PluginTerm};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, VecDeque};

pub(crate) struct Snapshot {
    pub candidates: Vec<Candidate>,
    pub entries: Vec<PatchCatalogEntry>,
    pub presets: Vec<Vec<FilterPreset>>,
    pub instrument_names: Vec<String>,
    /// The original TUI's Solo / Mute letters, so both apps share each plugin's key.
    pub plugin_menu: PluginMenu,
    /// The last listing and its Solo / Mute terms; search typing reuses it.
    listing: RefCell<Option<(String, Listing)>>,
}

impl Snapshot {
    pub fn build(
        mut candidates: Vec<Candidate>,
        users: &[(String, String)],
    ) -> Result<Self, String> {
        mark_monophonic(&mut candidates, users);
        // Preserve identity even when distinct plugins have identical display/name/category.
        let key = |entry: &PatchCatalogEntry| {
            (
                entry.display().to_owned(),
                entry.plugin_sort_key().to_owned(),
                entry.selector_category().map(str::to_owned),
            )
        };
        // PatchRoleIndex keys on display: isolate plugins before using the shared classifier.
        let mut role_indices: BTreeMap<_, Vec<&PatchCatalogEntry>> = BTreeMap::new();
        for candidate in &candidates {
            role_indices
                .entry((candidate.format.clone(), candidate.plugin_id.clone()))
                .or_default()
                .push(&candidate.entry);
        }
        let role_indices: BTreeMap<_, _> = role_indices
            .into_iter()
            .map(|(plugin, entries)| (plugin, role_index(&entries, users)))
            .collect();
        let ranks: HashMap<_, _> = candidates
            .iter()
            .map(|candidate| {
                let roles = &role_indices[&(candidate.format.clone(), candidate.plugin_id.clone())];
                let rank = preset_rank(roles, candidate.entry.display());
                (key(&candidate.entry), rank)
            })
            .collect();
        let mut by_entry: HashMap<_, VecDeque<Candidate>> = HashMap::new();
        let mut entries = Vec::with_capacity(candidates.len());
        for candidate in candidates {
            entries.push(candidate.entry.clone());
            by_entry
                .entry(key(&candidate.entry))
                .or_default()
                .push_back(candidate);
        }
        sort_for_selector(&mut entries, |entry| ranks[&key(entry)]);
        let candidates: Vec<_> = entries
            .iter()
            .map(|entry| by_entry.get_mut(&key(entry)).unwrap().pop_front().unwrap())
            .collect();
        let mut groups: BTreeMap<_, Vec<usize>> = BTreeMap::new();
        for (index, candidate) in candidates.iter().enumerate() {
            groups
                .entry((candidate.format.clone(), candidate.plugin_id.clone()))
                .or_default()
                .push(index);
        }
        let empty = PreparedPresets::build(&[], users, &PatchRoleIndex::default())?;
        let mut presets: Vec<_> = (0..FilterGroup::ALL.len())
            .map(|role| empty.for_role(role).to_vec())
            .collect();
        let mut matches: Vec<Vec<Vec<usize>>> = presets
            .iter()
            .map(|role| vec![Vec::new(); role.len()])
            .collect();
        for (plugin, indices) in &groups {
            let local: Vec<_> = indices
                .iter()
                .map(|&index| entries[index].clone())
                .collect();
            let prepared = PreparedPresets::build(&local, users, &role_indices[plugin])?;
            for (role, role_matches) in matches.iter_mut().enumerate() {
                for (preset, target) in prepared.for_role(role).iter().zip(role_matches) {
                    target.extend(preset.matches.iter().map(|&index| indices[index]));
                }
            }
        }
        for (role, role_matches) in presets.iter_mut().zip(matches) {
            for (preset, mut indices) in role.iter_mut().zip(role_matches) {
                indices.sort_unstable();
                preset.matches = indices.into();
            }
        }
        let instrument_names = candidates
            .iter()
            .map(|candidate| candidate.plugin_name.clone())
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        Ok(Self {
            plugin_menu: PluginMenu::new(&entries),
            candidates,
            entries,
            presets,
            instrument_names,
            listing: RefCell::default(),
        })
    }

    /// Roles and built-in presets with no patch under the Solo / Mute terms of `query` are hidden.
    /// Free-text terms are left out so typing a search never reshapes the panes.
    /// The overall `ALL`, each role's `ALL`, and user presets (kept for Delete) always stay.
    pub fn listing(&self, query: &str) -> Listing {
        let plugins: Vec<_> = query
            .split_whitespace()
            .filter(|term| PluginTerm::parse(term).is_some())
            .collect();
        let plugins = plugins.join(" ");
        if let Some((cached, listing)) = &*self.listing.borrow()
            && *cached == plugins
        {
            return listing.clone();
        }
        let has = |preset: &FilterPreset| {
            filter_candidates(&self.entries, &preset.matches, &plugins)
                .is_ok_and(|results| !results.is_empty())
        };
        let listing = Listing {
            roles: self
                .presets
                .iter()
                .enumerate()
                .map(|(role, presets)| role == 0 || has(&presets[0]))
                .collect(),
            presets: self
                .presets
                .iter()
                .map(|presets| {
                    presets
                        .iter()
                        .enumerate()
                        .map(|(index, preset)| index == 0 || preset.is_user || has(preset))
                        .collect()
                })
                .collect(),
        };
        *self.listing.borrow_mut() = Some((plugins, listing.clone()));
        listing
    }

    /// Each role holding the candidate, with its presets other than that role's ALL.
    pub fn memberships(&self, index: usize) -> Vec<(&'static str, Vec<&str>)> {
        let holds = |preset: &FilterPreset| preset.matches.binary_search(&index).is_ok();
        self.presets
            .iter()
            .enumerate()
            .skip(1)
            .filter(|(_, presets)| holds(&presets[0]))
            .map(|(role, presets)| {
                let names = presets[1..]
                    .iter()
                    .filter(|preset| holds(preset))
                    .map(|preset| preset.label.as_str())
                    .collect();
                (FilterGroup::ALL[role].label(), names)
            })
            .collect()
    }

    pub fn filter(&self, role: usize, preset: usize, query: &str) -> Result<Vec<usize>, String> {
        filter_candidates(&self.entries, &self.presets[role][preset].matches, query)
    }
}

/// Chord patches known to play one note at a time go to lead. `users` decides which patches are
/// chord, so the catalog's own marks, made without them, are replaced.
fn mark_monophonic(candidates: &mut [Candidate], users: &[(String, String)]) {
    let mut entries: Vec<_> = candidates.iter().map(|c| c.entry.clone()).collect();
    cmrt_patch_select::monophonic::mark_monophonic(&mut entries, users);
    for (candidate, entry) in candidates.iter_mut().zip(entries) {
        candidate.entry = entry;
    }
}

fn role_index(entries: &[&PatchCatalogEntry], users: &[(String, String)]) -> PatchRoleIndex {
    let normalized: Vec<_> = entries
        .iter()
        .map(|entry| entry.display().to_lowercase())
        .collect();
    PatchRoleIndex::build(
        entries
            .iter()
            .zip(&normalized)
            .map(|(entry, normalized)| PatchRoleInput {
                display: entry.display(),
                normalized_display: normalized,
                selector_category: entry.selector_category(),
                plugin: Some(entry.plugin_sort_key()),
            }),
        users,
    )
}

/// Which Role / Preset rows the left panes show; anything not yet computed is shown.
#[derive(Clone, Default)]
pub(crate) struct Listing {
    roles: Vec<bool>,
    presets: Vec<Vec<bool>>,
}

impl Listing {
    pub fn role(&self, role: usize) -> bool {
        self.roles.get(role).copied().unwrap_or(true)
    }

    pub fn preset(&self, role: usize, preset: usize) -> bool {
        self.presets
            .get(role)
            .and_then(|presets| presets.get(preset))
            .copied()
            .unwrap_or(true)
    }
}

#[cfg(test)]
pub(crate) mod tests;

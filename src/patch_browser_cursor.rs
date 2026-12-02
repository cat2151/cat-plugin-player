//! Cursor persistence uses the complete patch name and source identity, never a row.
use super::*;

impl Browser {
    pub(super) fn reveal_node_patch(&mut self, node: &crate::resident_ipc::NodeBrowser) {
        let (Some(snapshot), Some(preset)) = (&self.snapshot, &node.preset) else {
            return;
        };
        let index = crate::resident_node::unique_match(snapshot.candidates.iter().map(|patch| {
            if patch.format != node.plugin.format || patch.plugin_id != node.plugin.id {
                return 0;
            }
            if Some(patch.display.as_str()) == preset.path.as_deref() {
                return 4;
            }
            if patch.display == preset.label {
                return 3;
            }
            patch_suffix_score(&patch.display, &preset.label)
        }));
        if let Some(index) = index {
            self.role = snapshot
                .memberships(index)
                .first()
                .and_then(|(label, _)| {
                    FilterGroup::ALL
                        .iter()
                        .position(|role| role.label() == *label)
                })
                .unwrap_or_default();
            self.preset = 0;
            self.filter(false);
            self.selected = self.results.contains(&index).then_some(index);
            self.scroll_to_selected = true;
        }
    }

    pub fn saved_cursor(&self) -> Option<PatchIdentity> {
        self.restore_selected.clone().or_else(|| {
            let snapshot = self.snapshot.as_ref()?;
            snapshot.candidates.get(self.selected?).map(identity)
        })
    }

    /// Returns true when a saved cursor takes precedence over the playing patch.
    pub(super) fn reveal_saved_cursor(&mut self) -> bool {
        let Some(saved) = &self.restore_selected else {
            return false;
        };
        let Some(snapshot) = &self.snapshot else {
            return true;
        };
        self.selected = self
            .results
            .iter()
            .copied()
            .find(|&index| identity(&snapshot.candidates[index]) == *saved);
        self.restore_selected = None;
        self.scroll_to_selected = true;
        true
    }
}

/// A restored Surge state can supply "Category / Name" while the catalog
/// supplies "Root/Category/Name.fxp".
fn patch_suffix_score(display: &str, label: &str) -> u8 {
    let mut catalog = display.rsplit('/').map(str::trim);
    let mut current = label.rsplit('/').map(str::trim);
    let (Some(catalog_name), Some(current_name)) = (catalog.next(), current.next()) else {
        return 0;
    };
    let stem = catalog_name.strip_suffix(".fxp").unwrap_or(catalog_name);
    if current_name != catalog_name && current_name != stem {
        return 0;
    }
    match current.next() {
        None => 1,
        Some(category) if catalog.next() == Some(category) => 2,
        Some(_) => 0,
    }
}

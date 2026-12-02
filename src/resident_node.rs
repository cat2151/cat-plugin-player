use crate::{plugin_list::PluginKind, resident_ipc::NodeBrowser, App};

impl App {
    pub(super) fn node_is_effect(&self, node: &NodeBrowser) -> Option<bool> {
        if node.plugin.format == "CLAP"
            && cmrt_core::audio_effect::builtin_effect_plugins()
                .iter()
                .any(|plugin| plugin.plugin_id == node.plugin.id)
        {
            return Some(true);
        }
        match node
            .plugin
            .find(&self.plugins)
            .map(|index| self.plugins[index].kind)
        {
            Some(PluginKind::Instrument) => Some(false),
            Some(PluginKind::Effect) => Some(true),
            _ => None,
        }
    }

    pub(super) fn show_node_browser(&mut self, node: NodeBrowser) {
        self.report_resident_panes();
        self.resident.as_mut().unwrap().panes = None;
        let effect = self.node_is_effect(&node).unwrap_or(!node.event_input);
        if let Some(open) = node.kit_target().filter(|_| !effect) {
            self.show_resident(open);
            self.resident.as_mut().unwrap().live_kit = true;
            self.patch_browser.requests.applied = None;
            self.drum_browser.reveal_node = Some(node);
            self.sync_drum_catalog();
            return;
        }
        let open = node.target(effect);
        self.restore_resident_panes(open, ["ALL".into(), "ALL".into()], String::new());
        if effect {
            self.effect_browser.reveal_node = Some(node);
        } else {
            self.patch_browser.random_on_open = None;
            self.patch_browser.confirm_on_enter = false;
            self.patch_browser.reveal_node = Some(node);
        }
        self.show_resident(open);
    }
}

/// A short display name can recur within one plugin. Prefer an exact catalog
/// match, and only accept a weaker match when it identifies a single preset.
pub(super) fn unique_match(scores: impl Iterator<Item = u8>) -> Option<usize> {
    let mut best = 0;
    let mut index = None;
    for (i, score) in scores.enumerate() {
        if score > best {
            best = score;
            index = Some(i);
        } else if score == best {
            index = None;
        }
    }
    index
}

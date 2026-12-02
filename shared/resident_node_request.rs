//! Catalog identity supplied by an editor when browsing from a plugin node.
use super::Open;
use crate::host::PluginKey;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeBrowser {
    pub request: usize,
    pub master: bool,
    pub plugin: PluginKey,
    pub event_input: bool,
    /// Track index when the editor inferred a drum track. Plugin kind still decides routing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drum_track: Option<usize>,
    pub preset: Option<NodePreset>,
}

impl NodeBrowser {
    pub fn matches_target(&self, target: Open) -> bool {
        let instrument = self.kit_target().unwrap_or_else(|| self.target(false));
        target == instrument || target == self.target(true)
    }

    pub fn kit_target(&self) -> Option<Open> {
        let track = self.drum_track.filter(|_| !self.master)?;
        Some(Open::Kit {
            track,
            layer: None,
            // The REPL validates the project generation separately. The request is unique.
            song: 0,
            request: self.request as u64,
        })
    }

    /// The player echoes the opaque request number with each selection.
    pub fn target(&self, effect: bool) -> Open {
        match (effect, self.master) {
            (false, _) => Open::Patch {
                track: self.request,
            },
            (true, false) => Open::Effect {
                track: self.request,
                slot: None,
            },
            (true, true) => Open::MasterEffect {
                slot: Some(self.request),
            },
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodePreset {
    pub label: String,
    pub path: Option<String>,
    pub value: Option<String>,
}

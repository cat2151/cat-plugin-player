//! Short automatic labels; the original preset description remains searchable.
use super::{FavoriteCapture, PluginKey};

pub(super) fn default_name(capture: &FavoriteCapture, plugin: &PluginKey, effect: bool) -> String {
    capture
        .preset_name
        .as_deref()
        .map(|name| stem(name, &plugin.name, effect))
        .filter(|name| !name.is_empty())
        .unwrap_or(&plugin.name)
        .to_owned()
}

fn stem<'a>(name: &'a str, plugin: &str, effect: bool) -> &'a str {
    let mut name = name.trim();
    if effect
        && !plugin.is_empty()
        && let Some(preset) = name
            .strip_prefix(plugin)
            .and_then(|name| name.strip_prefix(':'))
    {
        name = preset.trim();
    }
    let name = cmrt_core::patch_stem(name);
    // Instrument extensions and tags are cmrt's; these are the effect and bank files it never reads.
    if let Some((stem, extension)) = name.rsplit_once('.')
        && !stem.is_empty()
        && ["fxb", "srgfx", "t3kpreset", "pst"]
            .iter()
            .any(|known| extension.eq_ignore_ascii_case(known))
    {
        return stem.trim();
    }
    name.trim()
}

#[cfg(test)]
#[path = "favorites_naming_tests.rs"]
mod tests;

//! Niner's instances each leave a thread that runs until the process ends; it crashes in
//! unloaded code once the last instance is gone (docs/adr/0048).
use crate::host::PluginInfo;

const NINER_CLAP_ID: &str = "com.hyperfocusdsp.niner";

/// Keeps Niner's module loaded until the process ends. Call before creating an instance.
pub(super) fn keep_loaded(plugin: &PluginInfo) {
    if plugin.format != "CLAP" || plugin.id != NINER_CLAP_ID {
        return;
    }
    // SAFETY: the host loads the same module right after, running the same initialization.
    // A module that does not load here fails there too, where the error is reported.
    if let Ok(module) = unsafe { libloading::Library::new(&plugin.bundle_path) } {
        std::mem::forget(module);
    }
}

#[cfg(test)]
#[path = "niner_tests.rs"]
mod tests;

//! Sweep the player's normal native cache.
#[cfg(test)]
use super::embedded::{SHIM_NAME, cleanup::sweep, shim_hash};
#[cfg(test)]
use std::{fs, path::Path};

pub(crate) fn run(
    mut wait_for_idle: impl FnMut() -> bool,
) -> Result<(), Box<dyn std::error::Error>> {
    if !wait_for_idle() {
        return Ok(());
    }
    super::embedded::cleanup::run(&super::cache_root()?, wait_for_idle)?;
    Ok(())
}

#[cfg(test)]
#[path = "native_cache_cleanup_tests.rs"]
mod tests;

//! Keep the native shim available even when cargo install deploys only the exe.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::io::Write;

#[path = "native_cache_cleanup.rs"]
pub mod cleanup;

const DLL: &[u8] = include_bytes!(env!("UAPMD_SHIM_DLL"));
pub const SHIM_NAME: &str = "uapmd_shim.dll";

pub fn shim_hash() -> String {
    let mut hash = DefaultHasher::new();
    DLL.hash(&mut hash);
    format!("{:016x}", hash.finish())
}

pub fn load_at(
    root: &std::path::Path,
) -> Result<libloading::Library, Box<dyn std::error::Error + Send + Sync>> {
    let directory = root.join("native").join(shim_hash());
    let path = directory.join(SHIM_NAME);
    match load_or_extract(&directory, &path) {
        // A cache sweep can remove an old DLL or its now-empty directory while
        // another process starts. Retry only if the cached file has disappeared.
        Err(_) if matches!(path.symlink_metadata(), Err(e) if e.kind() == std::io::ErrorKind::NotFound) => {
            load_or_extract(&directory, &path)
        }
        result => result,
    }
}

fn load_or_extract(
    directory: &std::path::Path,
    path: &std::path::Path,
) -> Result<libloading::Library, Box<dyn std::error::Error + Send + Sync>> {
    std::fs::create_dir_all(directory)?;
    if !path.is_file() {
        // Publish only complete DLLs; simultaneous app launches may race here.
        let temporary = directory.join(format!("{}.tmp", std::process::id()));
        let result = (|| -> std::io::Result<()> {
            let mut file = std::fs::File::create(&temporary)?;
            file.write_all(DLL)?;
            drop(file);
            match std::fs::rename(&temporary, path) {
                Ok(()) => Ok(()),
                Err(_) if path.is_file() => Ok(()),
                Err(error) => Err(error),
            }
        })();
        let _ = std::fs::remove_file(&temporary);
        result?;
    }
    // SAFETY: these are the exact shim bytes against which this exe was linked.
    // The caller retains the library until all native hosts have been destroyed.
    Ok(unsafe { libloading::Library::new(path)? })
}

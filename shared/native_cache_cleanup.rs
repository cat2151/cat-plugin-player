//! Sweep only generated shim DLLs in the caller's native cache.
use super::{shim_hash, SHIM_NAME};
use std::{
    fs, io,
    path::Path,
    sync::mpsc::{Receiver, TryRecvError},
    time::Duration,
};

pub const IDLE_DELAY: Duration = Duration::from_secs(2);

pub fn run(cache: &Path, mut wait_for_idle: impl FnMut() -> bool) -> io::Result<()> {
    if !wait_for_idle() {
        return Ok(());
    }
    sweep(&cache.join("native"), &shim_hash(), wait_for_idle)
}

pub(crate) fn sweep(
    root: &Path,
    current: &str,
    mut wait_for_idle: impl FnMut() -> bool,
) -> io::Result<()> {
    if !wait_for_idle() {
        return Ok(());
    }
    let metadata = match fs::symlink_metadata(root) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    if !metadata.is_dir() || is_link(&metadata) {
        return Ok(());
    }
    let mut entries = fs::read_dir(root)?;
    while wait_for_idle() {
        let Some(entry) = entries.next() else { break };
        let entry = entry?;
        let name = entry.file_name();
        let Some(hash) = name.to_str() else { continue };
        if hash.eq_ignore_ascii_case(current)
            || hash.len() != 16
            || !hash.bytes().all(|byte| byte.is_ascii_hexdigit())
        {
            continue;
        }
        if let Err(error) = remove_shim(&entry.path()) {
            match error.kind() {
                // Other processes may have loaded or already removed the DLL.
                io::ErrorKind::PermissionDenied | io::ErrorKind::NotFound => {}
                _ if matches!(error.raw_os_error(), Some(32 | 33)) => {}
                _ => eprintln!(
                    "Could not clean native cache {}: {error}",
                    entry.path().display()
                ),
            }
        }
    }
    Ok(())
}

fn remove_shim(directory: &Path) -> io::Result<()> {
    let metadata = fs::symlink_metadata(directory)?;
    if !metadata.is_dir() || is_link(&metadata) {
        return Ok(());
    }
    let dll = directory.join(SHIM_NAME);
    match fs::symlink_metadata(&dll) {
        Ok(metadata) if metadata.is_file() && !is_link(&metadata) => fs::remove_file(dll)?,
        Ok(_) => return Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    match fs::remove_dir(directory) {
        // A concurrent extraction or unrelated file can keep the directory alive.
        Err(error) if error.kind() == io::ErrorKind::DirectoryNotEmpty => Ok(()),
        result => result,
    }
}

fn is_link(metadata: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
    }
    #[cfg(not(windows))]
    metadata.is_symlink()
}

/// Wait while busy, and abort on shutdown even if an idle update was queued.
pub fn wait_for_idle(receiver: &Receiver<bool>, idle: &mut bool) -> bool {
    loop {
        match receiver.try_recv() {
            Ok(value) => *idle = value,
            Err(TryRecvError::Disconnected) => return false,
            Err(TryRecvError::Empty) if *idle => return true,
            Err(TryRecvError::Empty) => match receiver.recv() {
                Ok(value) => *idle = value,
                Err(_) => return false,
            },
        }
    }
}

pub fn background_priority() -> io::Result<()> {
    #[cfg(windows)]
    {
        const THREAD_MODE_BACKGROUND_BEGIN: i32 = 0x0001_0000;
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetCurrentThread() -> isize;
            fn SetThreadPriority(thread: isize, priority: i32) -> i32;
        }
        // This thread owns the pseudo-handle and exits after the sweep.
        if unsafe { SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN) } == 0 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}

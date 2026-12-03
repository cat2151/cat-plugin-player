use super::*;

fn put_shim(root: &Path, hash: &str) -> std::path::PathBuf {
    let dir = root.join(hash);
    fs::create_dir_all(&dir).unwrap();
    let dll = dir.join(SHIM_NAME);
    fs::write(&dll, b"old shim").unwrap();
    dll
}

#[test]
fn sweep_preserves_current_dll_and_removes_every_old_shim() {
    let root = crate::selection_tests::directory("dll-cleanup");
    let native = root.join("native");
    let current = put_shim(&native, "0123456789ABCDEF");
    let old = put_shim(&native, "0000000000000001");
    let other = put_shim(&native, "0000000000000002");
    let partial = other.with_file_name("123.tmp");
    fs::write(&partial, b"in progress").unwrap();
    let unrelated = put_shim(&native, "other-folder");
    let outside = put_shim(&root, "0000000000000003");

    sweep(&native, "0123456789abcdef", || false).unwrap();
    assert!(old.exists());
    sweep(&native, "0123456789abcdef", || true).unwrap();
    assert!(!old.parent().unwrap().exists());
    assert!(!other.exists());
    for kept in [&current, &partial, &unrelated, &outside] {
        assert!(kept.is_file(), "{} should be kept", kept.display());
    }
    fs::remove_dir_all(root).unwrap();
}

#[cfg(windows)]
#[test]
fn sweep_skips_a_loaded_shim() {
    if crate::native_library::process::isolated() {
        return;
    }
    let root = super::super::cache_root().unwrap();
    let current = shim_hash();
    let path = root.join("native").join(current).join(SHIM_NAME);
    let _loaded = super::super::embedded::load_at(&root).unwrap();
    sweep(&root.join("native"), "ffffffffffffffff", || true).unwrap();
    assert!(path.is_file());
}

#[cfg(windows)]
#[test]
fn locked_old_shim_is_removed_after_close_and_reextracted_by_its_loader() {
    use std::os::windows::fs::OpenOptionsExt;

    if crate::native_library::process::isolated() {
        return;
    }
    let root = super::super::cache_root().unwrap();
    let current = shim_hash();
    let path = root.join("native").join(&current).join(SHIM_NAME);
    let other_version = "ffffffffffffffff";
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::copy(env!("UAPMD_SHIM_DLL"), &path).unwrap();
    let locked = fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&path)
        .unwrap();
    sweep(&root.join("native"), other_version, || true).unwrap();
    assert!(path.is_file());
    drop(locked);
    sweep(&root.join("native"), other_version, || true).unwrap();
    assert!(!path.exists());
    let _reloaded = super::super::embedded::load_at(&root).unwrap();
    assert!(path.is_file());
}

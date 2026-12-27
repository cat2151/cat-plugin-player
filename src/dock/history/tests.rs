use super::*;

fn directory(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cat-layout-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir
}

fn files(directory: &Path) -> Vec<String> {
    let mut names: Vec<_> = (fs::read_dir(directory).unwrap())
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".toml"))
        .collect();
    names.sort();
    names
}

#[test]
fn sequence_breaks_timestamp_ties_and_duplicates_keep_the_first_file() {
    let directory = directory("history");
    let stamp = "2026-05-08_17-32-00";
    save_text(&directory, stamp, "[root]\nview = 'library'\n", None).unwrap();
    save_text(&directory, stamp, "[root]\nview = 'playback'\n", None).unwrap();
    save_text(
        &directory,
        "2026-05-08_17-32-01",
        "# same\n[root]\nview = \"library\"\n",
        None,
    )
    .unwrap();
    let names: Vec<_> = (entries(&directory).unwrap().into_iter())
        .map(|entry| entry.timestamp)
        .collect();
    assert_eq!(names, [format!("{stamp}_002"), format!("{stamp}_001")]);
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn naming_a_duplicate_changes_the_oldest_file_and_preserves_its_layout_text() {
    let directory = directory("name");
    let first = "2026-05-08_17-32-00";
    let later = "2026-05-08_17-32-01";
    let text = "# keep this\n[root]\nview = 'library' # and this\n";
    save_text(&directory, first, text, None).unwrap();
    save_text(&directory, later, text, Some("普段の \"作業\"")).unwrap();
    let saved = entries(&directory).unwrap();
    assert_eq!(saved.len(), 1);
    let entry = &saved[0];
    assert_eq!(entry.timestamp, format!("{first}_001"));
    assert_eq!(entry.name(), Some("普段の \"作業\""));
    set_pinned(&directory, entry, true).unwrap();
    save_text(&directory, later, text, None).unwrap();
    rename(&directory, entry, "別の名前").unwrap();
    let updated = fs::read_to_string(&entry.path).unwrap();
    assert!(updated.ends_with(text));
    assert!(snapshot(&updated).unwrap().pinned);
    assert_eq!(
        snapshot(&updated).unwrap().name.as_deref(),
        Some("別の名前")
    );
    rename(&directory, entry, "").unwrap();
    assert_eq!(entries(&directory).unwrap()[0].name(), None);
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn a_dock_kept_twice_is_one_file_beside_the_layout_file_and_its_text_reads_back() {
    let layout_file = directory("beside").join(crate::dock::persist::NAME);
    let directory = beside(&layout_file);
    assert_eq!(directory, layout_file.with_file_name("layouts"));
    let dock = file::read("[root]\nview = 'library'\n").unwrap();
    save(&directory, &dock).unwrap();
    save(&directory, &dock).unwrap();
    assert_eq!(files(&directory).len(), 1);
    save(&directory, &Dock::default()).unwrap();
    let saved = entries(&directory).unwrap();
    assert_eq!(saved.len(), 2);
    let kept = fs::read_to_string(&original_entry(&saved, &dock).unwrap().path).unwrap();
    assert_eq!(kept, file::write(&dock));
    assert_eq!(file::write(&file::read(&kept).unwrap()), file::write(&dock));
    fs::remove_dir_all(layout_file.parent().unwrap()).unwrap();
}

#[test]
fn a_save_waits_while_another_writer_holds_the_lock() {
    let directory = directory("lock");
    let held = lock(&directory).unwrap();
    let writer = {
        let directory = directory.clone();
        std::thread::spawn(move || {
            save_text(
                &directory,
                "2026-05-08_17-32-00",
                "[root]\nview = 'library'\n",
                None,
            )
        })
    };
    std::thread::sleep(std::time::Duration::from_millis(200));
    assert!(files(&directory).is_empty());
    assert!(!writer.is_finished());
    drop(held);
    writer.join().unwrap().unwrap();
    assert_eq!(files(&directory), ["2026-05-08_17-32-00_001.toml"]);
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn the_local_timestamp_has_the_width_the_file_names_are_read_with() {
    let stamp = crate::history::local_timestamp();
    assert_eq!(stamp.len(), 19, "{stamp}");
    assert!(
        (stamp.bytes().enumerate()).all(|(i, b)| if [4, 7, 13, 16].contains(&i) {
            b == b'-'
        } else if i == 10 {
            b == b'_'
        } else {
            b.is_ascii_digit()
        }),
        "{stamp}"
    );
}

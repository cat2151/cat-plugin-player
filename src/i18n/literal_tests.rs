//! Screen text written straight into the UI code instead of through `t()`.

/// Words with letters or kana/kanji; symbols alone ("—", "×") need no translation.
fn is_words(text: &str) -> bool {
    text.chars().any(|c| {
        c.is_ascii_alphabetic()
            || ('\u{3040}'..='\u{30ff}').contains(&c)
            || ('\u{4e00}'..='\u{9fff}').contains(&c)
    })
}

/// `(line, literal)` for each widget text written as a literal, before any `#[cfg(test)]`.
fn literals(source: &str) -> Vec<(usize, String)> {
    let widget = regex::Regex::new(
        r#"(?:\b(?:label|button|small_button|on_hover_text|on_disabled_hover_text|hint_text|heading|weak)\(|(?:RichText|Button|Window)::new\(|(?:selectable_label|checkbox)\([^,()]*,)\s*"((?:[^"\\]|\\.)*)""#,
    )
    .unwrap();
    let code = source.split("#[cfg(test)]").next().unwrap_or_default();
    code.lines()
        .enumerate()
        .flat_map(|(i, line)| {
            widget
                .captures_iter(line)
                .map(move |c| (i + 1, c[1].to_owned()))
                .collect::<Vec<_>>()
        })
        .filter(|(_, text)| is_words(text))
        .collect()
}

/// Every `.rs` under `dir`, except test files.
fn sources(dir: &std::path::Path, found: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy();
        if name.contains("test") {
            continue;
        }
        if path.is_dir() {
            sources(&path, found);
        } else if name.ends_with(".rs") {
            found.push(path);
        }
    }
}

#[test]
fn no_screen_text_is_written_as_a_literal() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    sources(&root.join("src"), &mut files);
    assert!(files.len() > 100, "{}", files.len());
    let mut found = Vec::new();
    for file in files {
        let source = std::fs::read_to_string(&file).unwrap();
        for (line, text) in literals(&source) {
            found.push(format!("{}:{line}: {text:?}", file.display()));
        }
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
}

#[test]
fn literal_screen_text_is_found() {
    let source = r#"
        ui.label("Play");
        ui.button(RichText::new("再生"));
        ui.selectable_label(on, "History");
        ui.small_button("Fold").on_hover_text("Hide the pane");
        ui.add(egui::TextEdit::singleline(&mut q).hint_text("検索"));
        ui.button("×");
        ui.heading("Settings");
        ui.weak("閉じる");
        ui.add(egui::Button::new("Down")).on_disabled_hover_text("Wait");
        ui.checkbox(&mut on, "Reorder");
        egui::Window::new("Rename favorite");
        ui.label(t("dock_fold"));
        ui.label(format!("{n} found"));
        #[cfg(test)]
        ui.label("Test only");
    "#;
    let texts: Vec<_> = literals(source).into_iter().map(|(_, t)| t).collect();
    assert_eq!(
        texts,
        [
            "Play",
            "再生",
            "History",
            "Fold",
            "Hide the pane",
            "検索",
            "Settings",
            "閉じる",
            "Down",
            "Wait",
            "Reorder",
            "Rename favorite"
        ]
    );
}

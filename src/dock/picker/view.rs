use super::*;

impl Session {
    pub(super) fn list(&mut self, ui: &mut egui::Ui) -> Action {
        if ui.input(|input| input.viewport().close_requested()) {
            return Action::Close;
        }
        if let Some(error) = &self.error {
            ui.colored_label(ui.visuals().error_fg_color, error);
        }
        if let Some(edit) = &mut self.name_edit {
            let action = edit.show(ui);
            let mut selected = self.selected;
            ui.add_enabled_ui(false, |ui| self.rows(ui, &mut selected));
            return action;
        }
        if self.presets.is_none() && self.edit_name(ui) {
            return Action::EditName;
        }
        let last = self.last_row();
        let mut input = ui.input_mut(|input| {
            let key = egui::Modifiers::NONE;
            let mut selected = self.selected;
            if input.consume_key(key, egui::Key::ArrowUp) {
                selected = selected.saturating_sub(1);
            }
            if input.consume_key(key, egui::Key::ArrowDown) {
                selected = (selected + 1).min(last);
            }
            Input {
                selected,
                confirm: input.consume_key(key, egui::Key::Enter),
                cancel: input.consume_key(key, egui::Key::Escape),
            }
        });
        match self.rows(ui, &mut input.selected) {
            Some(index) if !input.cancel => Action::TogglePin(index),
            _ => Action::Browse(input),
        }
    }

    /// The button that names the selected row's layout, and its key F2.
    fn edit_name(&self, ui: &mut egui::Ui) -> bool {
        let can_name = self.can_name();
        let edit = ui.add_enabled(can_name, egui::Button::new(t("layout_history_edit_name")));
        can_name
            && (edit.clicked()
                || ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::F2)))
    }

    /// The rows; the index of the kept layout whose pin was clicked.
    fn rows(&self, ui: &mut egui::Ui, selected_row: &mut usize) -> Option<usize> {
        egui::ScrollArea::vertical()
            .show(ui, |ui| {
                if let Some(presets) = &self.presets {
                    self.row(ui, selected_row, ORIGINAL_ROW, t("layout_history_original"));
                    for (index, preset) in presets.iter().enumerate() {
                        let label = egui::RichText::new(&preset.name);
                        let label = if preset.layout.is_err() {
                            label.color(ui.visuals().error_fg_color)
                        } else {
                            label
                        };
                        self.row(ui, selected_row, ORIGINAL_ROW + 1 + index, label);
                    }
                    return None;
                }
                let fixed = [
                    (self.original_name(), t("layout_history_original")),
                    (None, t("layout_history_initial")),
                ];
                for (index, (name, fallback)) in fixed.into_iter().enumerate() {
                    let label = match name {
                        Some(name) => format!("{name}  ·  {fallback}"),
                        None => fallback.to_owned(),
                    };
                    self.row(ui, selected_row, index, label);
                }
                let mut pin = None;
                for (index, entry) in self.entries.iter().enumerate() {
                    let label = egui::RichText::new(entry.name().unwrap_or(&entry.timestamp));
                    // A kept layout that does not read.
                    let label = if entry.snapshot.is_err() {
                        label.color(ui.visuals().error_fg_color)
                    } else {
                        label
                    };
                    let clicked = ui
                        .push_id(&entry.timestamp, |ui| {
                            ui.horizontal(|ui| {
                                let clicked = pin_button(ui, entry);
                                self.row(ui, selected_row, index + FIRST_KEPT, label);
                                clicked
                            })
                            .inner
                        })
                        .inner;
                    if clicked {
                        pin = Some(index);
                    }
                }
                pin
            })
            .inner
    }

    fn row(
        &self,
        ui: &mut egui::Ui,
        selected_row: &mut usize,
        index: usize,
        label: impl Into<egui::WidgetText>,
    ) {
        let selected = *selected_row == index;
        let response = ui.selectable_label(selected, label);
        if selected && self.selected != index {
            response.scroll_to_me(None);
        }
        if response.clicked() {
            *selected_row = index;
        }
    }
}

/// A pin drawn on a toggle; the kept layouts pinned are listed first.
fn pin_button(ui: &mut egui::Ui, entry: &history::Entry) -> bool {
    let pinned = entry.pinned();
    let label = if pinned {
        t("layout_history_unpin")
    } else {
        t("layout_history_pin")
    };
    let button = egui::Button::selectable(pinned, "").min_size(egui::vec2(24.0, 18.0));
    let response = ui.add_enabled(entry.snapshot.is_ok(), button);
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, response.enabled(), pinned, label)
    });
    let center = response.rect.center();
    let stroke = ui.style().interact_selectable(&response, pinned).fg_stroke;
    let outline = [
        (-4.0, -5.0),
        (4.0, -5.0),
        (3.0, -3.0),
        (3.0, -1.0),
        (5.0, 1.0),
        (-5.0, 1.0),
        (-3.0, -1.0),
        (-3.0, -3.0),
    ];
    ui.painter().add(egui::Shape::closed_line(
        (outline.into_iter())
            .map(|(x, y)| center + egui::vec2(x, y))
            .collect(),
        stroke,
    ));
    ui.painter().line_segment(
        [center + egui::vec2(0.0, 1.0), center + egui::vec2(0.0, 5.0)],
        stroke,
    );
    response.on_hover_text(label).clicked()
}

impl NameEdit {
    fn show(&mut self, ui: &mut egui::Ui) -> Action {
        if let Some(timestamp) = &self.timestamp {
            ui.small(timestamp);
        }
        let field =
            ui.add(egui::TextEdit::singleline(&mut self.draft).hint_text(t("layout_history_name")));
        if std::mem::take(&mut self.focus) {
            field.request_focus();
        }
        let entered = field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
        let escaped =
            ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        ui.horizontal(|ui| {
            let save = ui.button(t("layout_history_save_name")).clicked();
            let cancel = ui.button(t("layout_history_cancel_name")).clicked();
            if escaped || cancel {
                Action::CancelName
            } else if entered || save {
                Action::SaveName
            } else {
                Action::None
            }
        })
        .inner
    }
}

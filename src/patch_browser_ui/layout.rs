//! Bounded independent panes; the results own the remaining window area.
use super::*;

impl Browser {
    pub(super) fn panes(&mut self, ui: &mut egui::Ui, mut changed: bool) {
        if self.snapshot.is_none() {
            return;
        }
        let area = ui.available_rect_before_wrap();
        let gap = ui.spacing().item_spacing.x;
        let left_width = (area.width() * 0.24).clamp(112.0, 240.0);
        let left = egui::Rect::from_min_size(area.min, egui::vec2(left_width, area.height()));
        let right = egui::Rect::from_min_max(egui::pos2(left.max.x + gap, area.min.y), area.max);
        let role_height = (area.height() * 0.42).min(210.0);
        let role = egui::Rect::from_min_size(left.min, egui::vec2(left.width(), role_height));
        let preset = egui::Rect::from_min_max(egui::pos2(left.min.x, role.max.y + gap), left.max);
        pane(ui, role, t("patch_pane_role"), |ui| {
            changed |= self.roles(ui)
        });
        pane(ui, preset, t("patch_pane_type"), |ui| {
            changed |= self.presets(ui)
        });
        if changed {
            self.filter(true);
        }
        pane(ui, right, t("patch_pane_patches"), |ui| self.rows(ui));
        #[cfg(test)]
        ui.ctx().data_mut(|data| {
            data.insert_temp(egui::Id::unique("browser_panes"), [role, preset, right])
        });
        ui.advance_cursor_after_rect(area);
    }
    pub(super) fn roles(&mut self, ui: &mut egui::Ui) -> bool {
        let mut changed = false;
        egui::ScrollArea::vertical()
            .id_salt("patch_roles")
            .max_height(ui.available_height())
            .show(ui, |ui| {
                for (index, role) in FilterGroup::ALL.iter().enumerate() {
                    if !self.listing.role(index) {
                        continue;
                    }
                    if ui
                        .selectable_label(self.role == index, role.label())
                        .clicked()
                        && self.role != index
                    {
                        self.role = index;
                        self.preset = 0;
                        changed = true;
                    }
                }
            });
        changed
    }

    /// `[` / `]`: the previous / next listed Type, wrapping at either end.
    pub(super) fn step_preset(&mut self, forward: bool) {
        let Some(snapshot) = &self.snapshot else {
            return;
        };
        let listed: Vec<usize> = (0..snapshot.presets[self.role].len())
            .filter(|&index| self.listing.preset(self.role, index))
            .collect();
        let Some(at) = listed.iter().position(|&index| index == self.preset) else {
            return;
        };
        let next = listed[(at + if forward { 1 } else { listed.len() - 1 }) % listed.len()];
        if next != self.preset {
            self.preset = next;
            self.scroll_to_preset = true;
            self.filter(true);
        }
    }

    pub(super) fn presets(&mut self, ui: &mut egui::Ui) -> bool {
        let mut changed = false;
        let mut delete = None;
        let output = egui::ScrollArea::vertical()
            .id_salt("patch_presets")
            .max_height(ui.available_height())
            .show(ui, |ui| {
                for (index, preset) in self.snapshot.as_ref().unwrap().presets[self.role]
                    .iter()
                    .enumerate()
                {
                    if !self.listing.preset(self.role, index) {
                        continue;
                    }
                    crate::japanese_font::add_for_text(ui.ctx(), &preset.label);
                    ui.horizontal(|ui| {
                        let label = ui.selectable_label(self.preset == index, &preset.label);
                        if self.preset == index && std::mem::take(&mut self.scroll_to_preset) {
                            label.scroll_to_me(None);
                        }
                        if label.clicked() && self.preset != index {
                            self.preset = index;
                            changed = true;
                        }
                        if preset.is_user && ui.small_button(t("patch_delete")).clicked() {
                            delete = Some((
                                preset.group.role().unwrap().key().to_owned(),
                                preset.pattern.clone().unwrap(),
                            ));
                        }
                    });
                }
            });
        #[cfg(test)]
        ui.ctx().data_mut(|data| {
            data.insert_temp(
                egui::Id::unique("preset_scroll"),
                (
                    output.inner_rect,
                    output.state.clamped_offset().y,
                    output.content_size.y,
                ),
            )
        });
        #[cfg(not(test))]
        let _ = output;
        if let Some(delete) = delete {
            let store = self.store.as_mut().unwrap();
            let presets = store
                .presets
                .iter()
                .filter(|preset| **preset != delete)
                .cloned()
                .collect();
            if store.replace(presets) {
                self.rebuild_conditions();
            }
        }
        changed
    }
}

pub(crate) fn pane(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    title: &str,
    add: impl FnOnce(&mut egui::Ui),
) {
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.set_width((rect.width() - 16.0).max(1.0));
            ui.set_height((rect.height() - 16.0).max(1.0));
            ui.heading(title);
            add(ui);
        });
    });
}

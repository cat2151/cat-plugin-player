//! The routing pane: the instrument and effect rows, bypass and reordering.
use crate::App;
use eframe::egui;

pub(crate) mod effect_ui;
mod row;

impl App {
    pub(crate) fn routing_panel(&mut self, ui: &mut egui::Ui) {
        let ctx = &ui.ctx().clone();
        // Apply actions only after the rows are drawn.
        let busy = self.actions_busy();
        let mut add_favorite = None;
        let mut show: Option<i32> = None;
        let mut hide: Option<i32> = None;
        let mut remove: Option<i32> = None;
        let mut set_bypass = self
            .main_shortcut(ctx, egui::Key::B)
            .then_some(!self.effect_bypassed);
        let mut reorder = None;
        if self.main_shortcut(ctx, egui::Key::U)
            && let Some(id) = self.instrument_id()
        {
            if self.host.ui_is_visible(id) {
                hide = Some(id);
            } else {
                show = Some(id);
            }
        }
        // Reserve a fixed gutter so the scrollbar cannot cover row actions.
        ui.style_mut().spacing.scroll = egui::style::ScrollStyle {
            bar_width: 10.0,
            ..egui::style::ScrollStyle::solid()
        };
        egui::ScrollArea::vertical()
            .id_salt("routing_scroll")
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                // Text selection competes with dragging the routing handles.
                ui.style_mut().interaction.selectable_labels = false;
                let bypass = (!busy && self.effect_id().is_some()).then_some(self.effect_bypassed);
                if let Some(bypass) = row::header(ui, &self.routing_label(), bypass) {
                    set_bypass = Some(bypass);
                }
                for instance in &self.instances {
                    let effect = instance.kind == crate::plugin_list::PluginKind::Effect;
                    if self.selecting_master() && !effect {
                        continue;
                    }
                    let last = (self.favorites.active.iter())
                        .find(|(id, _)| *id == instance.id)
                        .and_then(|(_, favorite_id)| {
                            (self.favorites.library.entries.iter()).find(|f| &f.id == favorite_id)
                        })
                        .map(|favorite| (favorite.favorite, favorite.name.as_str()));
                    let ui_visible = self.host.ui_is_visible(instance.id);
                    let data = row::Row {
                        id: instance.id,
                        kind: instance.kind,
                        label: &instance.label,
                        bypassed: self.effect_bypassed && effect,
                        last,
                        ui_visible,
                        busy,
                        restoring: self.restoring,
                        can_favorite: self.favorites.error.is_none(),
                    };
                    let icons = &mut self.plugin_icons;
                    let config = &self.config_path;
                    let group = ui.group(|ui| {
                        row::show(ui, &data, |ui| icons.draw(ui, &instance.plugin, config))
                    });
                    let asked = &group.inner;
                    if asked.add_favorite {
                        add_favorite = Some(instance.id);
                    }
                    if asked.toggle_ui {
                        if ui_visible {
                            hide = Some(instance.id);
                        } else {
                            show = Some(instance.id);
                        }
                    }
                    if asked.remove {
                        remove = Some(instance.id);
                    }
                    if effect && !busy && !self.restoring {
                        if egui::DragAndDrop::payload::<i32>(ctx)
                            .is_some_and(|id| *id == instance.id)
                        {
                            ui.painter().rect_stroke(
                                group.response.rect,
                                4.0,
                                ui.visuals().selection.stroke,
                                egui::StrokeKind::Inside,
                            );
                        }
                        if group
                            .response
                            .dnd_hover_payload::<i32>()
                            .is_some_and(|id| *id != instance.id)
                        {
                            let after = ui.input(|input| {
                                input
                                    .pointer
                                    .interact_pos()
                                    .is_some_and(|p| p.y > group.response.rect.center().y)
                            });
                            let y = if after {
                                group.response.rect.bottom()
                            } else {
                                group.response.rect.top()
                            };
                            ui.painter().line_segment(
                                [
                                    egui::pos2(group.response.rect.left(), y),
                                    egui::pos2(group.response.rect.right(), y),
                                ],
                                egui::Stroke::new(3.0_f32, ui.visuals().selection.stroke.color),
                            );
                        }
                        if let Some(id) = group.response.dnd_release_payload::<i32>() {
                            let after = ui.input(|input| {
                                input
                                    .pointer
                                    .interact_pos()
                                    .is_some_and(|p| p.y > group.response.rect.center().y)
                            });
                            reorder = Some((*id, instance.id, after));
                        }
                    }
                }
            });

        if let Some(id) = egui::DragAndDrop::payload::<i32>(ctx)
            && let Some(instance) = self.instances.iter().find(|instance| instance.id == *id)
        {
            ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
            if let Some(pos) = ctx.pointer_interact_pos() {
                row::drag_preview(ctx, pos, &instance.label);
            }
        }

        if let Some((id, target, after)) = reorder {
            self.reorder_effect(id, target, after);
        }
        if let Some(id) = add_favorite {
            self.add_favorite(id);
        }
        if let Some(bypass) = set_bypass {
            self.set_effect_bypass(bypass);
        }
        if let Some(id) = show {
            self.open_editor(id);
        }
        if let Some(id) = hide {
            self.host.hide_ui(id);
        }
        if let Some(id) = remove {
            self.remove_plugin(id);
        }
    }
}

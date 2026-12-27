//! Keyboard prefixes and anchored popups for the two main-window menus.
use eframe::egui::{self, Event, Key};

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Menu {
    Settings,
    Analysis,
}

impl Menu {
    pub(crate) fn current(ctx: &egui::Context) -> Option<Self> {
        [Self::Settings, Self::Analysis]
            .into_iter()
            .find(|menu| egui::Popup::is_id_open(ctx, menu.id()))
    }

    pub(crate) fn help_page(self) -> crate::help_overlay::Page {
        match self {
            Self::Settings => crate::help_overlay::Page::Settings,
            Self::Analysis => crate::help_overlay::Page::Analysis,
        }
    }

    fn id(self) -> egui::Id {
        egui::Id::unique(match self {
            Self::Settings => "main_settings_menu",
            Self::Analysis => "main_analysis_menu",
        })
    }

    /// Opens the menu in the viewport being drawn.
    pub(crate) fn open(self, ctx: &egui::Context) {
        egui::Popup::open_id(ctx, self.id());
    }

    pub(crate) fn take(self, ctx: &egui::Context, key: Key) -> bool {
        let id = self.id().with("key");
        if ctx.data(|d| d.get_temp::<Key>(id)) == Some(key) {
            ctx.data_mut(|d| d.remove::<Key>(id));
            egui::Popup::close_all(ctx);
            true
        } else {
            false
        }
    }

    pub(crate) fn button(self, ui: &mut egui::Ui, contents: impl FnOnce(&mut egui::Ui)) {
        let hover = match self {
            Self::Settings => "menu_settings",
            Self::Analysis => "menu_analysis",
        };
        let response = ui
            .add(crate::hamburger::button())
            .on_hover_text(crate::i18n::t(hover));
        if response.clicked() {
            egui::Popup::toggle_id(ui.ctx(), self.id());
        }
        egui::Popup::from_response(&response)
            .id(self.id())
            .open_memory(None)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                ui.set_min_width(response.rect.width());
                if self == Self::Settings {
                    // The button sits in a narrow right-aligned allocation, not the menu body.
                    ui.set_width(
                        360.0_f32
                            .min(ui.ctx().content_rect().width() - 24.0)
                            .max(1.0),
                    );
                }
                contents(ui);
                ui.separator();
                if ui.button(crate::i18n::t("menu_help")).clicked() {
                    crate::help_overlay::open(ui.ctx(), self.help_page());
                }
            });
    }
}

/// Run before transport, SMF exit, and all other main-window handlers.
/// Keys in a menu belong only to that menu, even on the frame that closes it.
pub(crate) fn keyboard(ctx: &egui::Context, enabled: bool) {
    let menus = [Menu::Settings, Menu::Analysis];
    for menu in menus {
        ctx.data_mut(|d| d.remove::<Key>(menu.id().with("key")));
    }
    let mut open = Menu::current(ctx);
    if !enabled {
        if open.is_some() {
            egui::Popup::close_all(ctx);
        }
        return;
    }
    let editing = crate::patch_browser_ui::editing_text(ctx);
    let mut captured = open.is_some();
    let mut opened = None;
    let mut cancelled = false;
    let mut action = None;
    ctx.input_mut(|input| {
        input.events.retain(|event| match event {
            Event::Key {
                key,
                pressed,
                repeat,
                modifiers,
                ..
            } => {
                if !captured && !editing && *pressed && !repeat && modifiers.is_none() {
                    open = match key {
                        Key::D => Some(Menu::Settings),
                        Key::A => Some(Menu::Analysis),
                        _ => None,
                    };
                    if let Some(menu) = open {
                        opened = Some(menu);
                        captured = true;
                        return false;
                    }
                }
                if captured && *pressed && !repeat && modifiers.is_none() {
                    if *key == Key::Escape {
                        cancelled = true;
                        open = None;
                        action = None;
                    } else if let Some(menu) = open.take() {
                        action = Some((menu, *key));
                    }
                }
                !captured
            }
            Event::Text(_) if captured => false,
            _ => true,
        });
    });
    if let Some(menu) = opened {
        egui::Popup::open_id(ctx, menu.id());
    }
    if cancelled {
        egui::Popup::close_all(ctx);
    } else if let Some((menu, key)) = action {
        ctx.data_mut(|d| d.insert_temp(menu.id().with("key"), key));
    }
}

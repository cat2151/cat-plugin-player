//! `?` / F1 keybind overlay, one per window; while open it takes every key.
use crate::i18n::t;
use crate::patch_browser_ui::{editing_text, row_colors};
use eframe::egui::{self, Event, Key};

#[cfg(test)]
mod tests;

#[derive(Clone, Copy)]
pub(crate) enum Page {
    Main,
    /// The main window in SMF selection mode, where the sequence controls are replaced.
    Smf,
    Patch,
    Effect,
    Settings,
    Analysis,
    Drum,
    DrumSelect,
    DrumLive,
}

/// The keys of a bind: as typed, or words the catalog translates.
#[derive(Clone, Copy)]
enum Keys {
    Typed(&'static str),
    Words(&'static str),
}

use Keys::{Typed, Words};

impl Keys {
    fn text(self) -> &'static str {
        match self {
            Typed(keys) => keys,
            Words(key) => t(key),
        }
    }
}

/// A function's binds share one color; the colors alone mark the groups. Each bind's words are a
/// catalog key.
type Group = &'static [(Keys, &'static str)];

const MOVE: Group = &[
    (Typed("h j k l  ← ↓ ↑ →"), "help_move"),
    (Typed("PgUp  PgDn"), "help_ten_rows"),
    (Typed("Home  End"), "help_first_last"),
    (Words("help_keys_count"), "help_count"),
];

const DRUM: &[Group] = &[
    &[
        (Typed("h / ←   l / →"), "help_drum_focus"),
        (Typed("j k / ↓ ↑"), "help_one_row"),
        (Typed("PgUp PgDn"), "help_ten_rows_stop"),
        (Typed("Home End"), "help_first_last"),
    ],
    &[
        (Typed("Space (Kit)"), "help_load_cycle"),
        (Typed("Space (Note)"), "help_note_audition"),
        (Typed("Shift+Space (Note)"), "help_cycle"),
        (Typed("V"), "help_velocity_loop"),
        (Typed("P"), "help_stop_preview_tail"),
    ],
    &[
        (Typed("/ (Kit)"), "help_edit_search"),
        (Words("help_keys_search_confirm"), "help_confirm_revert"),
        (Typed("Enter / Esc"), "help_keep_kit_close"),
        (Typed("Ctrl+Shift+P"), "help_palette"),
    ],
];

const DRUM_SELECT: &[Group] = &[
    &[
        (Typed("h j k l"), "help_kit_note"),
        (Typed("PgUp PgDn"), "help_ten_rows"),
        (Typed("Home End"), "help_first_last"),
    ],
    &[
        (Typed("Space"), "help_preview"),
        (Typed("V"), "help_velocity"),
        (Typed("P"), "help_stop_preview"),
        (Typed("/"), "help_search"),
    ],
    &[(Typed("Ctrl+Shift+P"), "help_palette")],
];

const DRUM_LIVE: &[Group] = &[DRUM[0], &[(Typed("Space (Kit)"), "help_load_kit")], DRUM[2]];

const LIBRARY: Group = &[
    (Typed("Ctrl+Shift+P"), "help_palette"),
    (Typed("L"), "help_library_tabs"),
    (Typed("D"), "help_settings_menu"),
    (Typed("A"), "help_analysis_menu"),
];

const PANES: Group = &[
    (Typed("F6  Shift+F6"), "help_pane_move"),
    (Typed("Ctrl+F6"), "help_pane_fold"),
    (Typed("Ctrl+Shift+F6"), "help_fold_finder"),
];

const SETTINGS: &[Group] = &[
    &[
        (Typed("O"), "help_sort_favorites"),
        (Typed("N"), "help_favorites_by_name"),
        (Typed("D"), "help_clap_only"),
        (Typed("Y"), "help_rescan"),
        (Typed("R"), "help_rebuild_catalog"),
        (Typed("P  T  A"), "help_reopen_panes"),
        (Typed("L"), "help_layout_presets"),
        (Typed("H"), "help_layout_history"),
    ],
    &[(Typed("Esc"), "help_close_menu")],
];

const ANALYSIS: &[Group] = &[
    &[
        (Typed("A"), "help_analysis_labels"),
        (Typed("C"), "help_cycles"),
        (Typed("Z"), "help_trigger"),
        (Typed("G"), "help_red_guide"),
    ],
    &[(Typed("Esc"), "help_close_menu")],
];

const MAIN: &[Group] = &[
    &[
        (Typed("Space"), "help_play_stop"),
        (Typed("S"), "help_next_sequence"),
        (Typed("V"), "help_next_velocity"),
        (Typed("W"), "help_next_cc1"),
        (Typed("I"), "help_mml"),
        (Typed("M"), "help_macro_sweep"),
    ],
    &[
        (Typed("T"), "help_patches"),
        (Typed("G"), "help_drum_kits"),
        (Typed("R"), "help_random_in_filter"),
        (Typed("F"), "help_add_favorite"),
        (Typed("/"), "help_filter"),
    ],
    &[
        (Typed("E  X"), "help_effects"),
        (Typed("B"), "help_bypass"),
        (Typed("U"), "help_instrument_ui"),
        (Typed("O → a–z"), "help_effect_ui"),
    ],
    LIBRARY,
    PANES,
];

const SMF: &[Group] = &[
    &[
        (Typed("T"), "help_patches"),
        (Typed("G"), "help_drum_kits"),
        (Typed("F"), "help_add_favorite"),
        (Typed("/"), "help_filter"),
    ],
    &[
        (Typed("E  X"), "help_effects"),
        (Typed("B"), "help_bypass"),
        (Typed("U"), "help_instrument_ui"),
        (Typed("O → a–z"), "help_effect_ui"),
    ],
    LIBRARY,
    PANES,
    &[(Typed("Esc  Q"), "help_save_return")],
];

const PATCH: &[Group] = &[
    &[(Typed("Ctrl+Shift+P"), "help_palette")],
    MOVE,
    &[
        (Words("help_keys_random"), "help_random"),
        (Typed("Space"), "help_load_heavy"),
        (Typed("Enter  Esc"), "help_close"),
    ],
    &[
        (Typed("/"), "help_search"),
        (Typed("M"), "help_solo_mute"),
        (Typed("W"), "help_column_width"),
    ],
    &[(Typed("[  ]"), "help_prev_next_type")],
    &[(Typed("F"), "help_add_favorite")],
];

const EFFECT: &[Group] = &[
    &[(Typed("Ctrl+Shift+P"), "help_palette")],
    MOVE,
    &[
        (Typed("R"), "help_random"),
        (Typed("Enter  Esc"), "help_close"),
    ],
    &[
        (Typed("/"), "help_search"),
        (Typed("W"), "help_column_width"),
    ],
    &[(Typed("F"), "help_add_favorite")],
];

fn id(ctx: &egui::Context) -> egui::Id {
    egui::Id::unique("help_overlay").with(ctx.viewport_id())
}

pub(crate) fn open(ctx: &egui::Context, page: Page) {
    let id = id(ctx);
    ctx.data_mut(|data| {
        data.insert_temp(id, true);
        data.insert_temp(id.with("page"), page);
    });
    ctx.request_repaint();
}

pub(crate) fn is_open(ctx: &egui::Context) -> bool {
    // viewport_id also reads the context. Resolve it before taking the data lock.
    let id = id(ctx);
    ctx.data(|data| data.get_temp::<bool>(id)).unwrap_or(false)
}

/// Call before the window's other key handling, so Esc and every other key go to the overlay.
pub(crate) fn show(ctx: &egui::Context, page: Page) {
    let menu = if matches!(page, Page::Main | Page::Smf) {
        crate::main_menu::Menu::current(ctx)
    } else {
        None
    };
    let page = menu.map_or(page, |menu| menu.help_page());
    let id = id(ctx);
    let mut open = ctx.data(|data| data.get_temp::<bool>(id)).unwrap_or(false);
    if (open || menu.is_some() || !editing_text(ctx)) && ctx.input_mut(take_toggle) {
        open = !open;
        if open {
            ctx.data_mut(|data| data.insert_temp(id.with("page"), page));
        }
    }
    if !open {
        ctx.data_mut(|data| data.insert_temp(id, false));
        return;
    }
    open = !ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, Key::Escape));
    ctx.input_mut(|input| {
        input
            .events
            .retain(|event| !matches!(event, Event::Key { .. } | Event::Text(_)))
    });
    ctx.data_mut(|data| data.insert_temp(id, open));
    if !open {
        return;
    }
    crate::japanese_font::add(ctx);
    let page = ctx
        .data(|data| data.get_temp::<Page>(id.with("page")))
        .unwrap_or(page);
    let groups = match page {
        Page::Main => MAIN,
        Page::Smf => SMF,
        Page::Patch => PATCH,
        Page::Effect => EFFECT,
        Page::Settings => SETTINGS,
        Page::Analysis => ANALYSIS,
        Page::Drum => DRUM,
        Page::DrumSelect => DRUM_SELECT,
        Page::DrumLive => DRUM_LIVE,
    };
    let dark = ctx.global_style().visuals.dark_mode;
    egui::Area::new(id)
        .order(egui::Order::Tooltip)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                match page {
                    Page::Settings => {
                        ui.heading(t("help_heading_settings"));
                    }
                    Page::Analysis => {
                        ui.heading(t("help_heading_analysis"));
                    }
                    _ => {}
                }
                egui::Grid::new(id.with("grid"))
                    .spacing([16.0, 4.0])
                    .show(ui, |ui| {
                        for (slot, binds) in groups.iter().enumerate() {
                            let color = row_colors::color(slot, dark);
                            for (keys, words) in *binds {
                                ui.label(egui::RichText::new(keys.text()).monospace().color(color));
                                ui.label(t(words));
                                ui.end_row();
                            }
                        }
                    });
                ui.weak(t("help_footer"));
            });
        });
}

/// `?` arrives as Shift+`/` on most layouts, so its modifiers are not checked.
fn take_toggle(input: &mut egui::InputState) -> bool {
    let mut toggle = false;
    input.events.retain(|event| match event {
        Event::Key {
            key: Key::Questionmark | Key::F1,
            pressed,
            repeat,
            ..
        } => {
            toggle |= *pressed && !repeat;
            false
        }
        Event::Text(text) => text != "?",
        _ => true,
    });
    toggle
}

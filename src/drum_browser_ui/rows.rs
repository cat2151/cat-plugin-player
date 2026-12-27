//! Fixed column positions and separate metadata colors within each selectable row.
use super::*;
use crate::{drum_browser::Browser, i18n::t, patch_catalog::Candidate};
use egui::{Align2, Color32, Response, Sense};

pub(super) const GAP: f32 = 8.0;
const PLUGIN: Color32 = Color32::from_rgb(120, 195, 245);
const COUNT: Color32 = Color32::from_rgb(125, 210, 190);
const SIZE: Color32 = Color32::from_rgb(230, 195, 110);
const HEAVY: Color32 = Color32::from_rgb(255, 135, 190);

/// Catalog keys of the kit pane's column headings.
pub(super) const KIT_COLUMNS: [&str; 6] = [
    "drum_column_plugin",
    "drum_column_kit",
    "drum_column_path",
    "drum_column_notes",
    "drum_column_samples",
    "drum_column_status",
];

const NOTE_COLUMNS: [&str; 5] = [
    "",
    "drum_column_number",
    "drum_column_pitch",
    "drum_column_name",
    "drum_column_one_shot",
];

/// The kit pane's Status column.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum KitState {
    Unavailable,
    Loading,
    Loaded,
    Heavy,
    Ready,
}

impl KitState {
    pub(super) const ALL: [Self; 5] = [
        Self::Unavailable,
        Self::Loading,
        Self::Loaded,
        Self::Heavy,
        Self::Ready,
    ];

    pub(super) fn text(self) -> &'static str {
        t(match self {
            Self::Unavailable => "drum_state_unavailable",
            Self::Loading => "drum_state_loading",
            Self::Loaded => "drum_state_loaded",
            Self::Heavy => "drum_state_heavy",
            Self::Ready => "drum_state_ready",
        })
    }

    fn color(self, weak: Color32) -> Color32 {
        match self {
            Self::Unavailable | Self::Heavy => HEAVY,
            Self::Loading => SIZE,
            Self::Loaded => Color32::LIGHT_GREEN,
            Self::Ready => weak,
        }
    }
}

pub(super) fn kit_state(
    plugins: &[crate::ffi::PluginInfo],
    requests: &crate::patch_browser_requests::Requests,
    candidate: &Candidate,
) -> KitState {
    let installed = plugins.iter().any(|p| {
        p.id == candidate.plugin_id
            && p.format == candidate.format
            && p.kind == crate::plugin_list::PluginKind::Instrument
    });
    let key = identity(candidate);
    let loading = requests
        .preparing
        .as_ref()
        .or(requests.applying.as_ref())
        .is_some_and(|t| same(&identity(&t.candidate), &key));
    let applied = requests
        .applied
        .as_ref()
        .is_some_and(|c| same(&identity(c), &key));
    if !installed {
        KitState::Unavailable
    } else if loading {
        KitState::Loading
    } else if applied {
        KitState::Loaded
    } else if candidate.measurement.is_heavy_offline_load() {
        KitState::Heavy
    } else {
        KitState::Ready
    }
}

pub(super) fn kit_name(display: &str) -> &str {
    let name = display.rsplit(['/', '\\']).next().unwrap_or(display);
    if name.eq_ignore_ascii_case("main.sfz") {
        display
            .rsplit_once(['/', '\\'])
            .and_then(|(parent, _)| parent.rfind(['/', '\\']).map(|at| &display[at + 1..]))
            .unwrap_or(display)
    } else {
        name
    }
}

pub(super) fn kit_parent(candidate: &Candidate) -> String {
    candidate
        .display
        .rsplit_once(['/', '\\'])
        .map(|(parent, _)| parent.to_owned())
        .unwrap_or_else(|| {
            candidate
                .path
                .parent()
                .map_or_else(String::new, |parent| parent.display().to_string())
        })
}

pub(super) fn sample_size(candidate: &Candidate) -> String {
    candidate
        .measurement
        .sfz_sample_bytes
        .map_or(t("drum_size_unknown").into(), |bytes| {
            if bytes >= 1_000_000_000 {
                format!("{:.1} GB", bytes as f64 / 1e9)
            } else {
                format!("{:.1} MB", bytes as f64 / 1e6)
            }
        })
}

fn row(
    ui: &mut egui::Ui,
    widths: &[f32],
    cells: &[(&str, Color32)],
    selected: bool,
    header: bool,
    focused: bool,
) -> Response {
    let height = ui.text_style_height(&egui::TextStyle::Body) + 6.0;
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(
            widths.iter().sum::<f32>() + GAP * (widths.len() - 1) as f32,
            height,
        ),
        if header {
            Sense::hover()
        } else {
            Sense::click()
        },
    );
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::Role::Button,
            ui.is_enabled(),
            selected,
            cells
                .iter()
                .map(|(text, _)| *text)
                .collect::<Vec<_>>()
                .join(" · "),
        )
    });
    if selected && focused {
        super::focus::cursor(ui, rect);
    } else if selected || response.hovered() && !header {
        let fill = if selected {
            ui.visuals().selection.bg_fill
        } else {
            ui.visuals().widgets.hovered.weak_bg_fill
        };
        ui.painter().rect_filled(rect, 2.0, fill);
    }
    let mut x = rect.min.x + 3.0;
    for (&width, &(text, color)) in widths.iter().zip(cells) {
        let cell =
            egui::Rect::from_min_size(egui::pos2(x, rect.min.y), egui::vec2(width - 4.0, height));
        ui.painter()
            .with_clip_rect(cell.intersect(ui.clip_rect()))
            .text(
                egui::pos2(x, rect.center().y),
                Align2::LEFT_CENTER,
                text,
                egui::TextStyle::Body.resolve(ui.style()),
                color,
            );
        x += width + GAP;
    }
    response
}

fn header(ui: &mut egui::Ui, widths: &[f32], keys: &[&str]) {
    let weak = ui.visuals().weak_text_color();
    let cells: Vec<_> = (keys.iter())
        .map(|key| (if key.is_empty() { "" } else { t(key) }, weak))
        .collect();
    row(ui, widths, &cells, false, true, false);
}

pub(super) fn note_widths(ui: &egui::Ui, candidate: &Candidate) -> [f32; 5] {
    let font = egui::TextStyle::Body.resolve(ui.style());
    let measure = |text: &str| {
        ui.painter()
            .layout_no_wrap(text.into(), font.clone(), ui.visuals().text_color())
            .size()
            .x
            + 8.0
    };
    let mut name = 50.0_f32.max(measure(t("drum_column_name")));
    let mut one_shot = 68.0_f32.max(measure(t("drum_column_one_shot")));
    for note in notes(candidate).unwrap_or_default() {
        name = name.max(measure(crate::drum_browser::note_name(candidate, note)));
        one_shot = one_shot.max(measure(crate::drum_browser::one_shot(candidate, note)));
    }
    [
        14.0,
        30.0_f32.max(measure(t("drum_column_number"))),
        40.0_f32.max(measure(t("drum_column_pitch"))),
        name,
        one_shot,
    ]
}

/// The kit pane; returns the clicked kit's index.
pub(super) fn kits(
    ui: &mut egui::Ui,
    browser: &Browser,
    state: &dyn Fn(&Candidate) -> KitState,
) -> Option<usize> {
    let mut clicked = None;
    let widths = super::layout::kit_widths(browser, ui);
    egui::ScrollArea::both()
        .id_salt("drum_kits")
        .auto_shrink([false, false])
        .max_height(ui.available_height())
        .show(ui, |ui| {
            let weak = ui.visuals().weak_text_color();
            header(ui, &widths, &KIT_COLUMNS);
            for &index in &browser.results {
                let candidate = &browser.kits[index];
                let state = state(candidate);
                let heavy = candidate.measurement.is_heavy_offline_load();
                let count = notes(candidate).map_or("?".into(), |n| n.len().to_string());
                let size = sample_size(candidate);
                let selected = browser.selected == Some(index);
                let parent = kit_parent(candidate);
                let response = row(
                    ui,
                    &widths,
                    &[
                        (&candidate.plugin_name, PLUGIN),
                        (kit_name(&candidate.display), ui.visuals().text_color()),
                        (&parent, weak),
                        (&count, COUNT),
                        (&size, if heavy { HEAVY } else { SIZE }),
                        (state.text(), state.color(weak)),
                    ],
                    selected,
                    false,
                    browser.saved.focus == Focus::Kits,
                );
                if selected && browser.scroll {
                    response.scroll_to_me(Some(egui::Align::Center));
                }
                if response.clicked() {
                    clicked = Some(index);
                }
            }
        });
    clicked
}

/// The note pane of the selected kit; `playing` is the note sounding now. Returns the clicked
/// note.
pub(super) fn notes_of_kit(
    ui: &mut egui::Ui,
    browser: &Browser,
    playing: Option<u8>,
) -> Option<u8> {
    let Some(candidate) = browser.selected() else {
        ui.label(t("drum_no_kit"));
        return None;
    };
    let Some(available) = notes(candidate) else {
        ui.label(t("drum_notes_unknown"));
        return None;
    };
    if available.is_empty() {
        ui.label(t("drum_no_notes"));
        return None;
    }
    let selected = browser.saved.note(candidate);
    let widths = note_widths(ui, candidate);
    let mut clicked = None;
    egui::ScrollArea::both()
        .id_salt("drum_notes")
        .auto_shrink([false, false])
        .max_height(ui.available_height())
        .show(ui, |ui| {
            header(ui, &widths, &NOTE_COLUMNS);
            for note in available {
                let marker = if playing == Some(note) { "▶" } else { "" };
                let number = note.to_string();
                let pitch = super::feedback::pitch(note);
                let name = crate::drum_browser::note_name(candidate, note);
                let shot = crate::drum_browser::one_shot(candidate, note);
                let response = row(
                    ui,
                    &widths,
                    &[
                        (marker, Color32::LIGHT_GREEN),
                        (&number, COUNT),
                        (&pitch, PLUGIN),
                        (name, ui.visuals().text_color()),
                        (shot, SIZE),
                    ],
                    selected == Some(note),
                    false,
                    browser.saved.focus == Focus::Notes,
                );
                if selected == Some(note) && browser.scroll {
                    response.scroll_to_me(Some(egui::Align::Center));
                }
                if response.clicked() {
                    clicked = Some(note);
                }
            }
        });
    clicked
}

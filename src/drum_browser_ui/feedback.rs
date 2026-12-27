//! Prominent transport feedback and content-aware pane sizing.
use super::*;
use crate::i18n::{render, t};

pub(super) fn loading_color(elapsed: f32) -> egui::Color32 {
    if elapsed < 1.0 {
        return egui::Color32::from_rgb(255, 215, 100);
    }
    let phase = elapsed - 1.0;
    let brightness = 0.85 + 0.15 * (phase * std::f32::consts::TAU / 3.0).cos();
    egui::ecolor::Hsva::new((phase / 10.0).fract(), 0.55, brightness, 1.0).into()
}

pub(super) fn pitch(note: u8) -> String {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    format!("{}{}", NAMES[note as usize % 12], i16::from(note) / 12 - 1)
}

/// What the transport line above the panes says.
pub(super) enum Feedback {
    Loading {
        kit: String,
        elapsed: f32,
    },
    Preview {
        note: u8,
        velocity: u8,
        name: String,
    },
    Heavy,
    Finished,
    Stopped,
}

impl App {
    pub(crate) fn current_drum_note(&self) -> Option<u8> {
        self.drum_browser
            .audition_started
            .then(|| {
                self.instances
                    .iter()
                    .filter_map(|i| i.voice.as_ref())
                    .find_map(|v| v.drum_note())
            })
            .flatten()
    }

    pub(super) fn drum_feedback(&self) -> Feedback {
        let candidate = self.drum_browser.selected();
        if let Some((key, _)) = &self.drum_browser.awaiting {
            let elapsed = self
                .drum_browser
                .loading_since
                .map_or(0.0, |t| t.elapsed().as_secs_f32());
            Feedback::Loading {
                kit: key.display.clone(),
                elapsed,
            }
        } else if let Some(note) = self.current_drum_note() {
            let velocity = self
                .instances
                .iter()
                .filter_map(|i| i.voice.as_ref())
                .find(|v| v.drum_note() == Some(note))
                .map_or(0, |v| v.current_values().0);
            Feedback::Preview {
                note,
                velocity,
                name: candidate
                    .map_or("", |c| crate::drum_browser::note_name(c, note))
                    .to_owned(),
            }
        } else if candidate.is_some_and(|c| c.measurement.is_heavy_offline_load())
            && !self
                .patch_browser
                .requests
                .applied
                .as_ref()
                .zip(candidate)
                .is_some_and(|(a, b)| same(&identity(a), &identity(b)))
        {
            Feedback::Heavy
        } else if self.drum_browser.audition_started {
            Feedback::Finished
        } else {
            Feedback::Stopped
        }
    }
}

pub(super) fn show(ui: &mut egui::Ui, feedback: &Feedback) {
    let (text, color) = match feedback {
        Feedback::Loading { kit, elapsed } => (
            render("drum_loading", &[("kit", kit)]),
            loading_color(*elapsed),
        ),
        Feedback::Preview {
            note,
            velocity,
            name,
        } => {
            preview_row(ui, *note, *velocity, name);
            return;
        }
        Feedback::Heavy => (
            t("drum_heavy").to_owned(),
            egui::Color32::from_rgb(255, 135, 190),
        ),
        Feedback::Finished => (t("drum_finished").to_owned(), ui.visuals().text_color()),
        Feedback::Stopped => (t("drum_stopped").to_owned(), ui.visuals().text_color()),
    };
    let response = ui
        .add(egui::Label::new(egui::RichText::new(&text).size(20.0).strong().color(color)).wrap());
    if matches!(feedback, Feedback::Finished | Feedback::Stopped) {
        response.on_hover_ui(|ui| {
            crate::command_palette::shortcut_hint(ui, t("drum_preview"), "Space");
        });
    }
}

fn preview_row(ui: &mut egui::Ui, note: u8, velocity: u8, name: &str) {
    let font = egui::FontId::proportional(20.0);
    let color = egui::Color32::LIGHT_GREEN;
    let measure = |text: &str| {
        ui.painter()
            .layout_no_wrap(text.into(), font.clone(), color)
            .size()
            .x
    };
    let note_text = |note: &str| render("drum_preview_note", &[("note", note)]);
    let velocity_text = |velocity: &str| render("drum_preview_velocity", &[("velocity", velocity)]);
    let widths = [
        measure(t("drum_preview")),
        (0..128).map(|n| measure(&pitch(n))).fold(0.0_f32, f32::max),
        measure(&note_text("127")),
        measure(&velocity_text("127")),
    ];
    let texts = [
        t("drum_preview").to_owned(),
        pitch(note),
        note_text(&note.to_string()),
        velocity_text(&velocity.to_string()),
        name.to_owned(),
    ];
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 28.0), egui::Sense::hover());
    let mut x = rect.left();
    for (index, text) in texts.iter().enumerate() {
        let width = widths
            .get(index)
            .copied()
            .unwrap_or((rect.right() - x).max(0.0));
        let cell =
            egui::Rect::from_min_size(egui::pos2(x, rect.top()), egui::vec2(width, rect.height()));
        ui.painter()
            .with_clip_rect(cell.intersect(rect).intersect(ui.clip_rect()))
            .text(
                egui::pos2(x, rect.center().y),
                egui::Align2::LEFT_CENTER,
                text,
                font.clone(),
                color,
            );
        x += width + 16.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn text_positions(note: u8, velocity: u8, name: &str) -> Vec<(String, f32)> {
        let ctx = egui::Context::default();
        let output = crate::egui_frame::headless(ctx.run_ui(egui::RawInput::default(), |ui| {
            egui::CentralPanel::default().show(ui, |ui| preview_row(ui, note, velocity, name));
        }));
        output
            .shapes
            .into_iter()
            .filter_map(|s| match s.shape {
                egui::Shape::Text(t) => Some((t.galley.job.text.clone(), t.pos.x)),
                _ => None,
            })
            .collect()
    }
    #[test]
    fn preview_columns_do_not_shift_with_pitch_velocity_or_name_length() {
        let a = text_positions(69, 40, "Snare");
        let b = text_positions(70, 127, "Long percussion name");
        assert_eq!(a.len(), 5);
        assert_eq!(b.len(), 5);
        assert_eq!(a[1].0, "A4");
        assert_eq!(b[1].0, "A#4");
        for (a, b) in a.iter().zip(&b) {
            assert_eq!(a.1, b.1);
        }
    }
}
